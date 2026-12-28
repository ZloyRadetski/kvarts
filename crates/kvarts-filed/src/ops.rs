//! File manager operations for `kvarts-filed`:
//! rename, FreeDesktop Trash (move/restore/empty), permanent delete, open file / terminal,
//! Wayland file clipboard sync, and background Copy/Move job runner with conflict resolution.
use crate::{
    archive::{self, Fail, Scratch},
    convert, copy, fs,
    place::{Answer, Kind, Placer, Watch},
    trash, walk,
};
use kvarts_config::i18n::tr;
use kvarts_ipc::Client;
use kvarts_proto::{ContextApp, FileEvent, FileProps, OpenWithApp};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::CStr,
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::oneshot;

fn validate_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\0') {
        return Err(fs::say("This name cannot be used", ""));
    }
    Ok(trimmed)
}

pub fn guard_not_protected(path: &Path) -> Result<(), String> {
    if fs::is_protected_path(path) {
        return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
    }
    Ok(())
}

pub fn rename(path: &str, new_name: &str) -> Result<String, String> {
    let clean = validate_name(new_name)?;
    let src = fs::expand_tilde(path);
    guard_not_protected(&src)?;
    let parent = src.parent().ok_or_else(|| fs::say("This folder cannot be renamed", ""))?;
    let dst = parent.join(clean);
    if dst == src {
        return Ok(dst.display().to_string());
    }
    rename_free(&src, &dst)?;
    Ok(dst.display().to_string())
}

pub fn percent_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn rename_free(src: &Path, dst: &Path) -> Result<(), String> {
    copy::rename_new(src, dst).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { copy::taken(dst) } else { copy::about(src, e) })
}

pub fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(idx) if idx > 0 => (&name[..idx], &name[idx..]),
        _ => (name, ""),
    };
    for i in 1..10_000u32 {
        let cand = dir.join(format!("{stem} ({i}){ext}"));
        if cand.symlink_metadata().is_err() {
            return cand;
        }
    }
    dir.join(format!("{stem}_{}{ext}", SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)))
}

pub fn delete_permanent(paths: &[String]) -> Result<(), String> {
    for raw in paths {
        let p = fs::expand_tilde(raw);
        guard_not_protected(&p)?;
        if p.symlink_metadata().is_ok() {
            copy::remove_any(&p)?;
            trash::forget(&p);
        }
    }
    Ok(())
}

pub fn touch(dir: &str, name: &str) -> Result<String, String> {
    let clean = validate_name(name)?;
    let base = fs::expand_tilde(dir);
    if fs::is_system_readonly_dir(&base) {
        return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
    }
    let dst = base.join(clean);
    if dst.symlink_metadata().is_ok() {
        return Err(fs::say("“{name}” already exists", clean));
    }
    std::fs::OpenOptions::new().write(true).create_new(true).open(&dst).map_err(|e| fs::why(&e))?;
    Ok(dst.display().to_string())
}

/// How a batch rename makes a new name
#[derive(Default)]
pub struct Renaming {
    pub find: String,
    pub replace: String,
    /// `{n}`, `{name}`, `{date}`; empty: `find` is replaced in the whole name
    pub template: String,
    pub start: u64,
    pub digits: usize,
}

impl Renaming {
    fn name(&self, src: &Path, idx: usize) -> Option<String> {
        let old = src.file_name()?.to_str()?;
        if self.template.trim().is_empty() {
            return Some(if self.find.is_empty() { old.to_string() } else { old.replace(&self.find, &self.replace) });
        }
        let dir = src.is_dir();
        let ext = if dir { "" } else { src.extension().and_then(|e| e.to_str()).unwrap_or("") };
        let stem = if dir { old } else { src.file_stem()?.to_str()? };
        let mut out = self.template.replace("{n}", &format!("{:0w$}", self.start + idx as u64, w = self.digits.min(9)));
        if out.contains("{date}") {
            use std::os::unix::fs::MetadataExt;
            let secs = src.symlink_metadata().map(|m| m.mtime()).unwrap_or(0);
            let mut tm: libc::tm = unsafe { std::mem::zeroed() };
            unsafe { libc::localtime_r(&secs, &mut tm) };
            out = out.replace("{date}", &format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday));
        }
        // the old name last: a "{n}" written in it is not a number
        out = out.replace("{name}", stem);
        if !ext.is_empty() && !self.template.contains('.') {
            out.push('.');
            out.push_str(ext);
        }
        Some(out)
    }
}

/// `(old, new)` of those that change
fn batch_plan(paths: &[String], how: &Renaming) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut plan: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (idx, raw) in paths.iter().enumerate() {
        let src = fs::expand_tilde(raw);
        guard_not_protected(&src)?;
        let parent = src.parent().ok_or_else(|| fs::say("There is no such file or folder", ""))?;
        let new_name = how.name(&src, idx).ok_or_else(|| "Invalid name".to_string())?;
        let dst = parent.join(validate_name(&new_name)?);
        if dst != src {
            plan.push((src, dst));
        }
    }
    let sources: HashSet<&Path> = plan.iter().map(|(s, _)| s.as_path()).collect();
    let mut targets = HashSet::new();
    for (_, dst) in &plan {
        // a name one of these files gives up now is free
        if !targets.insert(dst.as_path()) || (copy::exists(dst) && !sources.contains(dst.as_path())) {
            return Err(copy::taken(dst));
        }
    }
    Ok(plan)
}

/// What the files would be called, and why it cannot be done
pub fn batch_names(paths: &[String], how: &Renaming) -> (Vec<String>, Option<String>) {
    let names = paths.iter().enumerate().map(|(i, p)| how.name(&fs::expand_tilde(p), i).unwrap_or_default()).collect();
    (names, batch_plan(paths, how).err())
}

/// All of them or none. Returns `(old, new)` in the order it was done.
pub fn batch_rename(paths: &[String], how: &Renaming) -> Result<Vec<(String, String)>, String> {
    let plan = batch_plan(paths, how)?;
    let mut left: Vec<&(PathBuf, PathBuf)> = plan.iter().collect();
    let mut done: Vec<(String, String)> = vec![];
    while !left.is_empty() {
        let at = left.iter().position(|(_, dst)| !copy::exists(dst)).unwrap_or(0);
        let (src, dst) = left.remove(at);
        if let Err(e) = rename_free(src, dst) {
            for (old, new) in done.iter().rev() {
                let _ = rename_free(Path::new(new), Path::new(old));
            }
            return Err(e);
        }
        done.push((src.display().to_string(), dst.display().to_string()));
    }
    Ok(done)
}

/// Start a program and forget it. Something has to wait for its end, or it stays in the process list as a zombie.
fn launch(cmd: &mut Command) -> std::io::Result<()> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn open_file(path: &str) -> Result<(), String> {
    let p = fs::expand_tilde(path);
    launch(Command::new("xdg-open").arg(&p)).map_err(|e| fs::why(&e))
}

pub fn open_terminal(dir: &str) {
    let p = fs::expand_tilde(dir);
    let cwd = if p.is_dir() { p } else { fs::home_dir() };
    let mut candidates: Vec<String> = Vec::new();
    // the one chosen in Settings (xdg-terminals.list), else $TERMINAL, else whichever is installed
    let apps = kvarts_config::desktop::applications("");
    if let Some(prog) = kvarts_config::desktop::terminal(&apps).and_then(|id| apps.iter().find(|a| a.id == id).and_then(|a| a.program())) {
        candidates.push(prog);
    }
    if let Ok(term) = std::env::var("TERMINAL")
        && !term.trim().is_empty()
    {
        candidates.push(term);
    }
    for t in ["kitty", "alacritty", "foot", "wezterm", "ghostty", "konsole", "gnome-terminal", "xfce4-terminal", "xterm"] {
        candidates.push(t.to_string());
    }
    for term in candidates {
        if launch(Command::new(&term).current_dir(&cwd)).is_ok() {
            return;
        }
    }
}

/// Sync copied/cut files to Wayland clipboard (`x-special/gnome-copied-files`) if `wl-copy` exists.
pub fn sync_wayland_clipboard(op: &str, paths: &[String]) {
    if paths.is_empty() || (op != "copy" && op != "cut") {
        return;
    }
    let mut payload = String::from(op);
    for p in paths {
        payload.push('\n');
        payload.push_str("file://");
        payload.push_str(&percent_encode_path(p));
    }
    if let Ok(mut child) = Command::new("wl-copy")
        .args(["-t", "x-special/gnome-copied-files"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.as_bytes());
        }
        let _ = child.wait();
    }
}

pub fn copy_plain_text(text: &str) {
    if text.is_empty() {
        return;
    }
    if let Ok(mut child) = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

pub fn duplicate(paths: &[String]) -> Result<Vec<String>, String> {
    let mut created = Vec::new();
    for raw in paths {
        let src = fs::expand_tilde(raw);
        let parent = src.parent().ok_or_else(|| fs::say("This folder cannot be copied", ""))?;
        if fs::is_system_readonly_dir(parent) {
            return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
        }
        let name = src.file_name().and_then(|n| n.to_str()).ok_or_else(|| fs::say("There is no such file or folder", ""))?;
        let dst = unique_dest(parent, name);
        copy::copy_tree(&src, &dst)?;
        created.push(dst.display().to_string());
    }
    Ok(created)
}

pub fn make_link(target: &str, dest_dir: &str) -> Result<String, String> {
    let src = fs::expand_tilde(target);
    let dest = if dest_dir.trim().is_empty() {
        src.parent().ok_or_else(|| fs::say("This is not a folder", ""))?.to_path_buf()
    } else {
        fs::expand_tilde(dest_dir)
    };
    if fs::is_system_readonly_dir(&dest) {
        return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
    }
    let name = src.file_name().and_then(|n| n.to_str()).ok_or_else(|| fs::say("There is no such file or folder", ""))?;
    let link_base = fs::say("Link to {name}", &name);
    let dst = unique_dest(&dest, &link_base);
    std::os::unix::fs::symlink(&src, &dst).map_err(|e| fs::why(&e))?;
    Ok(dst.display().to_string())
}

fn find_in_path(bin: &str) -> bool {
    let Ok(path_var) = std::env::var("PATH") else { return false };
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return true;
        }
    }
    false
}

/// Known editors/IDEs that support opening folders and files directly from the context menu.
const KNOWN_CONTEXT_EDITORS: &[(&str, &str, &str, &str)] = &[
    ("code", "VS Code", "visual-studio-code", "code"),
    ("codium", "VSCodium", "vscodium", "codium"),
    ("cursor", "Cursor", "cursor", "cursor"),
    ("zed", "Zed", "dev.zed.Zed", "zed"),
    ("zeditor", "Zed", "dev.zed.Zed", "zeditor"),
    ("windsurf", "Windsurf", "windsurf", "windsurf"),
    ("kate", "Kate", "kate", "kate"),
    ("subl", "Sublime Text", "sublime-text", "subl"),
    ("neovide", "Neovide", "neovide", "neovide"),
];

pub fn context_apps() -> Vec<ContextApp> {
    let mut out = Vec::new();
    let mut seen_names: HashSet<&str> = HashSet::new();
    for &(id, name, icon, bin) in KNOWN_CONTEXT_EDITORS {
        if find_in_path(bin) && seen_names.insert(name) {
            out.push(ContextApp {
                id: id.into(),
                name: name.into(),
                icon: icon.into(),
                kind: "editor".into(),
            });
        }
    }
    out
}

pub fn open_in_app(app_id: &str, path: &str) -> Result<(), String> {
    let p = fs::expand_tilde(path);
    let Some(&(_, _, _, bin)) = KNOWN_CONTEXT_EDITORS.iter().find(|&&(id, _, _, _)| id == app_id) else {
        return Err(fs::say("The program {name} is not found", app_id));
    };
    launch(Command::new(bin).arg(&p)).map_err(|e| fs::why(&e))
}

pub fn file_hash(path_str: &str) -> Result<(String, String), String> {
    let p = fs::expand_tilde(path_str);
    if !p.is_file() {
        return Err(fs::say("This is not a file", ""));
    }
    let run_sum = |cmd: &str| -> Result<String, String> {
        let out = Command::new(cmd).arg(&p).output().map_err(|e| fs::why(&e))?;
        if !out.status.success() {
            return Err(format!("{cmd} failed"));
        }
        let s = String::from_utf8_lossy(&out.stdout);
        Ok(s.split_whitespace().next().unwrap_or("").to_string())
    };
    let sha256 = run_sum("sha256sum")?;
    let md5 = run_sum("md5sum").unwrap_or_default();
    Ok((sha256, md5))
}

// ---- Properties, Chmod & Open With ----------------------------------------------------------------------------

fn uid_name(uid: u32) -> String {
    let pw = unsafe { libc::getpwuid(uid) };
    if pw.is_null() {
        return uid.to_string();
    }
    let name_ptr = unsafe { (*pw).pw_name };
    if name_ptr.is_null() {
        uid.to_string()
    } else {
        unsafe { CStr::from_ptr(name_ptr) }.to_string_lossy().into_owned()
    }
}

fn gid_name(gid: u32) -> String {
    let gr = unsafe { libc::getgrgid(gid) };
    if gr.is_null() {
        return gid.to_string();
    }
    let name_ptr = unsafe { (*gr).gr_name };
    if name_ptr.is_null() {
        gid.to_string()
    } else {
        unsafe { CStr::from_ptr(name_ptr) }.to_string_lossy().into_owned()
    }
}

/// Filesystems the kernel makes up: their files take no space, whatever size they claim (/proc/kcore: 128 TB).
/// autofs is here because reading it would mount things.
fn is_virtual_fs(path: &Path) -> bool {
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()) else { return false };
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut st) } != 0 {
        return false;
    }
    matches!(
        st.f_type as u32,
        0x9fa0          // proc
        | 0x6265_6572   // sysfs
        | 0x6462_6720   // debugfs
        | 0x7472_6163   // tracefs
        | 0x7363_6673   // securityfs
        | 0x0027_e0eb   // cgroup
        | 0x6367_7270   // cgroup2
        | 0xcafe_4a11   // bpf
        | 0x6165_676c   // pstore
        | 0xde5e_81e4   // efivarfs
        | 0x6265_6570   // configfs
        | 0x6573_5543   // fusectl
        | 0x4249_4e4d   // binfmt_misc
        | 0x1980_0202   // mqueue
        | 0x1cd1        // devpts
        | 0x0187        // autofs
    )
}

/// Adds up everything inside a folder, to the end. `report` gets the running numbers a few times a second;
/// it returns false when nobody waits for them any more. Returns false when stopped.
fn count_folder(props: &mut FileProps, root: &Path, dev: u64, mut report: impl FnMut(&FileProps) -> bool) -> bool {
    let (items, bytes, unreadable) = (AtomicUsize::new(0), AtomicU64::new(0), AtomicUsize::new(0));
    let linked = Mutex::new(HashSet::new());
    let visit = |dir: &walk::Dir, list: std::io::Result<std::fs::ReadDir>, stop: &AtomicBool, into: &mut Vec<walk::Dir>| {
        let Ok(list) = list else {
            unreadable.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let (mut n, mut size) = (0, 0);
        let add = |n: &mut usize, size: &mut u64| {
            items.fetch_add(std::mem::take(n), Ordering::Relaxed);
            bytes.fetch_add(std::mem::take(size), Ordering::Relaxed);
        };
        for entry in list.flatten() {
            n += 1;
            if n == 256 {
                add(&mut n, &mut size);
                if stop.load(Ordering::Relaxed) {
                    return;
                }
            }
            // does not follow links
            let Ok(m) = entry.metadata() else { continue };
            if m.is_dir() {
                let path = entry.path();
                if m.dev() == dir.dev || !is_virtual_fs(&path) {
                    into.push(walk::Dir { path, depth: dir.depth + 1, dev: m.dev() });
                }
            } else if m.is_file() && (m.nlink() < 2 || linked.lock().unwrap().insert((m.dev(), m.ino()))) {
                // a file with several names takes its space once
                size += m.len();
            }
        }
        add(&mut n, &mut size);
    };
    let tally = |props: &mut FileProps| {
        props.item_count = items.load(Ordering::Relaxed) as _;
        props.total_size = bytes.load(Ordering::Relaxed);
        props.unreadable = unreadable.load(Ordering::Relaxed) as _;
    };
    let top = walk::Dir { path: root.to_path_buf(), depth: 0, dev };
    let whole = walk::walk(vec![top], Duration::from_millis(200), visit, || {
        tally(props);
        report(props)
    });
    tally(props);
    whole
}

pub fn mime_of(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "inode/directory".into();
    }
    if let Ok(out) = Command::new("xdg-mime").args(["query", "filetype"]).arg(path).output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (_, mime, _) = fs::classify(&ext, false);
    mime.to_string()
}

/// `report` gets the properties at once and, for a folder, again while its contents are counted;
/// the last time with `counting` off. It returns false to stop.
pub fn props_of(path_str: &str, mut report: impl FnMut(&FileProps) -> bool) -> Result<(), String> {
    let p = fs::expand_tilde(path_str);
    let sym = std::fs::symlink_metadata(&p).map_err(|e| fs::why(&e))?;
    let is_symlink = sym.file_type().is_symlink();
    let symlink_target = if is_symlink {
        std::fs::read_link(&p).map(|t| t.display().to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    let meta = std::fs::metadata(&p).unwrap_or(sym);
    let is_dir = meta.is_dir();
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(path_str).to_string();
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (kind, _, _) = fs::classify(&ext, is_dir);
    let mime = mime_of(&p, is_dir);

    let virtual_fs = is_virtual_fs(&p);

    let mode = meta.mode() & 0o7777;
    let owner = uid_name(meta.uid());
    let group = gid_name(meta.gid());

    let mut props = FileProps {
        name,
        path: p.display().to_string(),
        kind: kind.into(),
        mime,
        is_dir,
        is_symlink,
        symlink_target,
        size: meta.len(),
        total_size: if is_dir { 0 } else { meta.len() },
        item_count: 0,
        counting: is_dir && !virtual_fs,
        unreadable: 0,
        virtual_fs,
        mtime: meta.mtime(),
        mode,
        owner,
        group,
        readable: (mode & 0o400) != 0,
        writable: (mode & 0o200) != 0,
        executable: (mode & 0o100) != 0,
    };
    if report(&props) && props.counting && count_folder(&mut props, &p, meta.dev(), &mut report) {
        props.counting = false;
        report(&props);
    }
    Ok(())
}

pub fn chmod(path_str: &str, mode: u32) -> Result<String, String> {
    let p = fs::expand_tilde(path_str);
    guard_not_protected(&p)?;
    let perms = std::fs::Permissions::from_mode(mode & 0o7777);
    std::fs::set_permissions(&p, perms).map_err(|e| fs::why(&e))?;
    Ok(p.display().to_string())
}

fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = fs::home_dir();
    if let Ok(xdg_home) = std::env::var("XDG_DATA_HOME")
        && !xdg_home.trim().is_empty()
    {
        dirs.push(PathBuf::from(xdg_home));
    } else {
        dirs.push(home.join(".local/share"));
    }
    let mut added_sys = false;
    if let Ok(xdg) = std::env::var("XDG_DATA_DIRS") {
        for part in xdg.split(':').map(str::trim).filter(|s| !s.is_empty()) {
            dirs.push(PathBuf::from(part));
            added_sys = true;
        }
    }
    if !added_sys {
        dirs.push(PathBuf::from("/usr/local/share"));
        dirs.push(PathBuf::from("/usr/share"));
    }
    dirs
}

fn desktop_dirs() -> Vec<PathBuf> {
    data_dirs().into_iter().map(|d| d.join("applications")).collect()
}

fn current_lang() -> (String, String) {
    let raw = std::env::var("LC_MESSAGES")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("LANG").ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    let base = raw.split('.').next().unwrap_or("").split('@').next().unwrap_or("");
    let short = base.split('_').next().unwrap_or("");
    (base.to_string(), short.to_string())
}

fn expand_mime_types(mime: &str) -> Vec<String> {
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut parents: HashMap<String, Vec<String>> = HashMap::new();
    for base in data_dirs() {
        let mime_dir = base.join("mime");
        if let Ok(content) = std::fs::read_to_string(mime_dir.join("aliases")) {
            for line in content.lines() {
                let mut it = line.split_whitespace();
                if let (Some(a), Some(c)) = (it.next(), it.next()) {
                    aliases.entry(a.to_string()).or_insert_with(|| c.to_string());
                }
            }
        }
        if let Ok(content) = std::fs::read_to_string(mime_dir.join("subclasses")) {
            for line in content.lines() {
                let mut it = line.split_whitespace();
                if let (Some(child), Some(parent)) = (it.next(), it.next()) {
                    parents.entry(child.to_string()).or_default().push(parent.to_string());
                }
            }
        }
    }

    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let push = |m: String, seen: &mut HashSet<String>, queue: &mut VecDeque<String>, out: &mut Vec<String>| {
        if !m.is_empty() && seen.insert(m.clone()) {
            out.push(m.clone());
            queue.push_back(m);
        }
    };

    push(mime.to_string(), &mut seen, &mut queue, &mut out);
    while let Some(cur) = queue.pop_front() {
        if let Some(canon) = aliases.get(&cur) {
            push(canon.clone(), &mut seen, &mut queue, &mut out);
        }
        if let Some(ps) = parents.get(&cur) {
            for p in ps {
                push(p.clone(), &mut seen, &mut queue, &mut out);
            }
        }
        // Per FreeDesktop shared-mime-info spec, all text/* types subclass text/plain.
        if cur.starts_with("text/") && cur != "text/plain" {
            push("text/plain".to_string(), &mut seen, &mut queue, &mut out);
        }
    }
    out
}

fn mimeapps_associations(mimes: &[String]) -> (HashSet<String>, HashSet<String>) {
    let mime_set: HashSet<&str> = mimes.iter().map(String::as_str).collect();
    let mut added = HashSet::new();
    let mut removed = HashSet::new();
    let home = fs::home_dir();
    let mut paths = Vec::new();
    if let Ok(cfg) = std::env::var("XDG_CONFIG_HOME")
        && !cfg.trim().is_empty()
    {
        paths.push(PathBuf::from(cfg).join("mimeapps.list"));
    } else {
        paths.push(home.join(".config/mimeapps.list"));
    }
    for d in desktop_dirs() {
        paths.push(d.join("mimeapps.list"));
    }
    for path in paths {
        let Ok(content) = std::fs::read_to_string(&path) else { continue };
        let mut section = "";
        for line in content.lines() {
            let l = line.trim();
            if l.starts_with('[') {
                section = l;
                continue;
            }
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            if !mime_set.contains(k.trim()) {
                continue;
            }
            for id in v.split(';').map(str::trim).filter(|s| s.ends_with(".desktop")) {
                match section {
                    "[Default Applications]" | "[Added Associations]" => {
                        if !removed.contains(id) {
                            added.insert(id.to_string());
                        }
                    }
                    "[Removed Associations]" => {
                        removed.insert(id.to_string());
                    }
                    _ => {}
                }
            }
        }
    }
    (added, removed)
}

pub fn open_with_list(path_str: &str) -> (String, Vec<OpenWithApp>) {
    let p = fs::expand_tilde(path_str);
    let is_dir = p.is_dir();
    let mime = mime_of(&p, is_dir);
    let expanded = expand_mime_types(&mime);
    let expanded_set: HashSet<&str> = expanded.iter().map(String::as_str).collect();
    let prefix = mime.split('/').next().unwrap_or("");
    let wild = format!("{prefix}/*");

    let (lang_full, _) = current_lang();
    let all = kvarts_config::desktop::applications(&lang_full);
    let default_id = kvarts_config::desktop::default_for(&mime, &all).unwrap_or_default();
    let (added, removed) = mimeapps_associations(&expanded);

    let mut ranked: Vec<(u8, OpenWithApp)> = Vec::new();
    for app in all.into_iter().filter(|a| !a.exec.is_empty()) {
        let id = app.id;
        let is_default = !default_id.is_empty() && id == default_id;
        if (app.hidden || app.no_display) && !is_default {
            continue;
        }
        let exact = app.mimes.iter().any(|m| m == &mime) || added.contains(&id);
        let inherited = app.mimes.iter().any(|m| expanded_set.contains(m.as_str()) || m == &wild);
        let is_removed = removed.contains(&id) && !is_default;
        let tier: u8 = if is_default {
            0
        } else if !is_removed && exact {
            1
        } else if !is_removed && inherited {
            2
        } else {
            3
        };
        let recommended = tier < 3;
        ranked.push((tier, OpenWithApp { desktop_id: id, name: app.name, icon: app.icon, is_default, recommended }));
    }

    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
    let apps = ranked.into_iter().map(|(_, app)| app).collect();
    (mime, apps)
}

pub fn open_with(path_str: &str, desktop_id: &str, set_default: bool) -> Result<(), String> {
    let p = fs::expand_tilde(path_str);
    let clean_id = validate_name(desktop_id)?;
    if set_default {
        let mime = mime_of(&p, p.is_dir());
        kvarts_config::desktop::set_default(&[mime.as_str()], clean_id).map_err(|e| e.to_string())?;
    }
    let desktop_path = kvarts_config::desktop::find(clean_id).ok_or_else(|| fs::say("The program {name} is not found", clean_id))?;

    if launch(Command::new("gio").arg("launch").arg(&desktop_path).arg(&p)).is_ok() {
        return Ok(());
    }
    // Fallback if `gio` is unavailable
    launch(Command::new("gtk-launch").arg(clean_id.trim_end_matches(".desktop")).arg(&p)).map_err(|e| fs::why(&e))
}

// ---- Undo / Redo Stack ----------------------------------------------------------------------------------------

const MAX_UNDO: usize = 50;

/// One step back (or forward again): what to do, and what the menu calls it.
#[derive(Debug, Clone)]
pub struct UndoAction {
    label: String,
    step: Step,
}

#[derive(Debug, Clone)]
enum Step {
    /// `(from, to)`
    Move(Vec<(String, String)>),
    Trash(Vec<String>),
    /// paths inside a trash
    Restore(Vec<String>),
    Mkdir(String),
    Rmdir(String),
}

impl UndoAction {
    pub fn rename(old: &str, new: &str) -> Self {
        Self { label: kvarts_config::i18n::tr("Rename"), step: Step::Move(vec![(new.into(), old.into())]) }
    }
    /// `(where it was, where it is in the trash)`
    pub fn trash(items: Vec<(String, String)>) -> Self {
        Self { label: kvarts_config::i18n::tr("Move to Trash"), step: Step::Restore(items.into_iter().map(|(_, t)| t).collect()) }
    }
    pub fn mkdir(path: &str) -> Self {
        Self { label: kvarts_config::i18n::tr("New folder"), step: Step::Rmdir(path.into()) }
    }
    /// `(old, new)`
    pub fn renamed(items: Vec<(String, String)>) -> Self {
        Self { label: kvarts_config::i18n::tr("Rename"), ..Self::moved(items) }
    }

    pub fn moved(items: Vec<(String, String)>) -> Self {
        Self { label: kvarts_config::i18n::tr("Move"), step: Step::Move(items.into_iter().rev().map(|(old, new)| (new, old)).collect()) }
    }
    /// a new empty file or a link
    pub fn made(label: &str, path: &str) -> Self {
        Self { label: kvarts_config::i18n::tr(label), step: Step::Trash(vec![path.into()]) }
    }
    pub fn copied(created: Vec<String>) -> Self {
        Self { label: kvarts_config::i18n::tr("Copy"), step: Step::Trash(created) }
    }
}

#[derive(Default)]
pub struct UndoStack {
    undo: Vec<UndoAction>,
    redo: Vec<UndoAction>,
}

impl UndoStack {
    pub fn push(&mut self, action: UndoAction) {
        self.undo.push(action);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn state_event(&self) -> FileEvent {
        FileEvent::UndoState {
            can_undo: !self.undo.is_empty(),
            undo_label: self.undo.last().map(|a| a.label.clone()).unwrap_or_default(),
            can_redo: !self.redo.is_empty(),
            redo_label: self.redo.last().map(|a| a.label.clone()).unwrap_or_default(),
        }
    }

    /// The next step of Undo (`back`) or Redo
    pub fn pop(&mut self, back: bool) -> Option<UndoAction> {
        if back { self.undo.pop() } else { self.redo.pop() }
    }

    /// What is left of that step goes back where it was, its reverse to the other side.
    pub fn applied(&mut self, back: bool, rest: Option<UndoAction>, reverse: Option<UndoAction>) {
        let (here, there) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        here.extend(rest);
        there.extend(reverse);
    }
}

/// What came of an [`UndoAction`]
#[derive(Default)]
pub struct Applied {
    /// takes back what was done just now
    pub reverse: Option<UndoAction>,
    /// could not be done yet because a name is taken; may be tried again
    pub rest: Option<UndoAction>,
    pub error: Option<String>,
}

/// Do a step of Undo or Redo. Nothing is ever replaced: a name taken meanwhile is an error.
pub fn apply(action: &UndoAction) -> Applied {
    let some = |ok: bool, step: Step| ok.then(|| UndoAction { label: action.label.clone(), step });
    match &action.step {
        Step::Move(items) => {
            let (mut done, mut rest, mut error) = (vec![], vec![], None);
            for (from, to) in items {
                let (f, t) = (Path::new(from), Path::new(to));
                let res = t.parent().map_or(Ok(()), |d| std::fs::create_dir_all(d).map_err(|e| copy::about(d, e))).and_then(|_| copy::move_any(f, t));
                match res {
                    Ok(()) => done.push((to.clone(), from.clone())),
                    Err(e) => {
                        if copy::exists(f) && copy::exists(t) {
                            rest.push((from.clone(), to.clone()));
                        }
                        error = error.or(Some(e));
                    }
                }
            }
            done.reverse();
            Applied { reverse: some(!done.is_empty(), Step::Move(done)), rest: some(!rest.is_empty(), Step::Move(rest)), error }
        }
        Step::Trash(paths) => {
            let (moved, error) = trash::trash(paths);
            Applied { reverse: some(!moved.is_empty(), Step::Restore(moved.into_iter().map(|(_, t)| t).collect())), rest: None, error }
        }
        Step::Restore(items) => {
            let (back, error) = trash::restore(items);
            Applied { reverse: some(!back.is_empty(), Step::Trash(back.into_iter().map(|(_, p)| p).collect())), rest: None, error }
        }
        Step::Mkdir(path) => {
            let error = std::fs::create_dir(path).err().map(|e| copy::about(Path::new(path), e));
            Applied { reverse: some(error.is_none(), Step::Rmdir(path.clone())), rest: None, error }
        }
        Step::Rmdir(path) => {
            let error = std::fs::remove_dir(path).err().map(|e| fs::why(&e));
            Applied { reverse: some(error.is_none(), Step::Mkdir(path.clone())), rest: None, error }
        }
    }
}

// ---- Background Copy / Move Job Runner ------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ConflictAnswer {
    pub action: String, // "overwrite" | "skip" | "rename" | "cancel"
    pub apply_all: bool,
    pub new_name: String,
}

struct RunningJob {
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    pause_gate: Arc<(Mutex<bool>, Condvar)>,
    pending_conflict: Mutex<Option<oneshot::Sender<ConflictAnswer>>>,
}

#[derive(Default)]
pub struct JobManager {
    jobs: Mutex<HashMap<String, Arc<RunningJob>>>,
}

impl JobManager {
    fn new_job(&self, job_id: &str) -> Arc<RunningJob> {
        let job = Arc::new(RunningJob {
            cancel: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            pause_gate: Arc::new((Mutex::new(false), Condvar::new())),
            pending_conflict: Mutex::new(None),
        });
        self.jobs.lock().unwrap().insert(job_id.to_string(), job.clone());
        job
    }

    pub fn cancel(&self, job_id: &str) {
        if let Some(job) = self.jobs.lock().unwrap().get(job_id) {
            job.cancel.store(true, Ordering::Relaxed);
            job.paused.store(false, Ordering::Relaxed);
            let (lock, cv) = &*job.pause_gate;
            *lock.lock().unwrap() = false;
            cv.notify_all();
            if let Some(tx) = job.pending_conflict.lock().unwrap().take() {
                let _ = tx.send(ConflictAnswer { action: "cancel".into(), apply_all: false, new_name: String::new() });
            }
        }
    }

    pub fn pause(&self, job_id: &str) {
        if let Some(job) = self.jobs.lock().unwrap().get(job_id) {
            job.paused.store(true, Ordering::Relaxed);
            let (lock, _) = &*job.pause_gate;
            *lock.lock().unwrap() = true;
        }
    }

    pub fn resume(&self, job_id: &str) {
        if let Some(job) = self.jobs.lock().unwrap().get(job_id) {
            job.paused.store(false, Ordering::Relaxed);
            let (lock, cv) = &*job.pause_gate;
            *lock.lock().unwrap() = false;
            cv.notify_all();
        }
    }

    pub fn resolve(&self, job_id: &str, ans: ConflictAnswer) {
        if let Some(job) = self.jobs.lock().unwrap().get(job_id)
            && let Some(tx) = job.pending_conflict.lock().unwrap().take()
        {
            let _ = tx.send(ans);
        }
    }

    pub fn start(
        self: &Arc<Self>,
        job_id: String,
        op: String,
        sources: Vec<String>,
        dest_dir: String,
        client: Client<FileEvent>,
        undo: Arc<Mutex<UndoStack>>,
    ) {
        let job = self.new_job(&job_id);
        let mgr = self.clone();
        let title = titled(&sources);

        tokio::task::spawn_blocking(move || {
            let mut moved_pairs: Vec<(String, String)> = Vec::new();
            let res = run_job(&job_id, &op, &title, &sources, &dest_dir, &client, &job, &mut moved_pairs);
            mgr.jobs.lock().unwrap().remove(&job_id);
            // a cancelled or failed job too: what it has done can be taken back
            if !moved_pairs.is_empty() {
                let act = if op == "move" {
                    UndoAction::moved(moved_pairs)
                } else {
                    UndoAction::copied(moved_pairs.into_iter().map(|(_, dst)| dst).collect())
                };
                let ev = {
                    let mut u = undo.lock().unwrap();
                    u.push(act);
                    u.state_event()
                };
                client.send(ev);
            }
            emit_job_end(&client, job_id, op, title, dest_dir, res);
        });
    }

    /// A job of a program that reads files and makes new ones. `work` says `false` when it was cancelled
    /// and lists what it has made, for Undo.
    fn launch(
        self: &Arc<Self>,
        job_id: String,
        op: &'static str,
        title: String,
        dest_dir: String,
        to: Reports,
        work: impl FnOnce(&mut JobCtx, &mut Vec<String>) -> Result<bool, Fail> + Send + 'static,
    ) {
        let job = self.new_job(&job_id);
        let mgr = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut made = vec![];
            let mut ctx = JobCtx::new(&job_id, op, &title, &dest_dir, &to.client, &job, 1, 0);
            ctx.emit("", true);
            let res = match work(&mut ctx, &mut made) {
                Ok(true) => Ok(JobEnd::Done(ctx.done_files.max(1), ctx.total_bytes)),
                Ok(false) | Err(Fail::Stopped) => Ok(ctx.end_cancelled()),
                Err(Fail::Locked { archive, wrong }) => {
                    (to.locked)(archive, wrong);
                    Ok(ctx.end_cancelled())
                }
                Err(Fail::Other(e)) => Err(e),
            };
            mgr.jobs.lock().unwrap().remove(&job_id);
            if !made.is_empty() {
                let ev = {
                    let mut u = to.undo.lock().unwrap();
                    u.push(UndoAction::copied(made));
                    u.state_event()
                };
                to.client.send(ev);
            }
            emit_job_end(&to.client, job_id, op.into(), title, dest_dir, res);
        });
    }

    /// `path`: a whole archive, into a folder of its own or straight into `dest_dir`
    pub fn start_extract(self: &Arc<Self>, job_id: String, path: String, dest_dir: String, into_subdir: bool, to: Reports) {
        let (title, dest) = (titled(std::slice::from_ref(&path)), dest_dir.clone());
        self.launch(job_id, "extract", title, dest_dir, to, move |ctx, made| extract_whole(ctx, made, &path, &dest, into_subdir));
    }

    /// Some of what is in an archive, by the paths it is shown under
    pub fn start_take(self: &Arc<Self>, job_id: String, paths: Vec<String>, dest_dir: String, to: Reports) {
        let (title, dest) = (titled(&paths), dest_dir.clone());
        self.launch(job_id, "extract", title, dest_dir, to, move |ctx, made| extract_some(ctx, made, &paths, &dest));
    }

    pub fn start_compress(self: &Arc<Self>, job_id: String, paths: Vec<String>, dest_path: String, format: String, to: Reports) {
        let title = titled(std::slice::from_ref(&dest_path));
        let dest_dir = Path::new(&dest_path).parent().map(|p| p.display().to_string()).unwrap_or_default();
        self.launch(job_id, "compress", title, dest_dir, to, move |ctx, made| {
            let paths: Vec<PathBuf> = paths.iter().map(|p| fs::expand_tilde(p)).collect();
            for p in &paths {
                scan_totals(p, &mut ctx.total_files, &mut ctx.total_bytes);
            }
            let dst = pack(&paths, &fs::expand_tilde(&dest_path), &format, &mut |n, g| ctx.tick(n, g))?;
            made.push(dst.display().to_string());
            Ok(true)
        });
    }

    pub fn start_convert(self: &Arc<Self>, job_id: String, paths: Vec<String>, format: String, dest_dir: String, to: Reports) {
        let (title, dest) = (titled(&paths), dest_dir.clone());
        self.launch(job_id, "convert", title, dest_dir, to, move |ctx, made| convert(ctx, made, &paths, &format, &dest));
    }
}

/// Where a job says how it goes
pub struct Reports {
    pub client: Client<FileEvent>,
    pub undo: Arc<Mutex<UndoStack>>,
    /// an archive needs a password, and whether the one given was wrong
    pub locked: Box<dyn FnOnce(PathBuf, bool) + Send>,
}

fn titled(paths: &[String]) -> String {
    match paths {
        [one] => Path::new(one).file_name().and_then(|n| n.to_str()).unwrap_or(one).to_string(),
        many => tr("Files: {n}").replace("{n}", &many.len().to_string()),
    }
}

/// A job that does not even start
pub fn refuse_job(client: &Client<FileEvent>, job_id: &str, dest_dir: &str, why: String) {
    emit_job_end(client, job_id.into(), "copy".into(), String::new(), dest_dir.into(), Err(why));
}

fn emit_job_end(
    client: &Client<FileEvent>,
    job_id: String,
    op: String,
    title: String,
    dest_dir: String,
    res: Result<JobEnd, String>,
) {
    match res {
        Ok(JobEnd::Done(files, bytes)) => client.send(FileEvent::JobProgress {
            job_id,
            op,
            title,
            dest_dir,
            current: String::new(),
            done_files: files,
            total_files: files,
            done_bytes: bytes,
            total_bytes: bytes,
            speed_bps: 0,
            eta_secs: 0,
            state: "done".into(),
            error: String::new(),
        }),
        Ok(JobEnd::Cancelled(files, total_files, bytes, total_bytes)) => client.send(FileEvent::JobProgress {
            job_id,
            op,
            title,
            dest_dir,
            current: String::new(),
            done_files: files,
            total_files,
            done_bytes: bytes,
            total_bytes,
            speed_bps: 0,
            eta_secs: 0,
            state: "cancelled".into(),
            error: String::new(),
        }),
        Err(error) => client.send(FileEvent::JobProgress {
            job_id,
            op,
            title,
            dest_dir,
            current: String::new(),
            done_files: 0,
            total_files: 0,
            done_bytes: 0,
            total_bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            state: "error".into(),
            error,
        }),
    }
}

enum JobEnd {
    Done(u64, u64),
    Cancelled(u64, u64, u64, u64),
}

struct JobCtx<'a> {
    job_id: &'a str,
    op: &'a str,
    title: &'a str,
    dest_dir: &'a str,
    client: &'a Client<FileEvent>,
    job: &'a RunningJob,
    total_files: u64,
    total_bytes: u64,
    done_files: u64,
    done_bytes: u64,
    /// bytes of the files a program has already finished with
    base: u64,
    last_emit: Instant,
    speed_window: VecDeque<(Instant, u64)>,
    /// "Apply to all", for each kind of conflict apart: joining all folders does not mean replacing all files
    default_action: HashMap<Kind, Answer>,
}

impl<'a> JobCtx<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        job_id: &'a str,
        op: &'a str,
        title: &'a str,
        dest_dir: &'a str,
        client: &'a Client<FileEvent>,
        job: &'a RunningJob,
        total_files: u64,
        total_bytes: u64,
    ) -> Self {
        let now = Instant::now();
        let mut speed_window = VecDeque::with_capacity(32);
        speed_window.push_back((now, 0));
        Self {
            job_id,
            op,
            title,
            dest_dir,
            client,
            job,
            total_files,
            total_bytes,
            done_files: 0,
            done_bytes: 0,
            base: 0,
            last_emit: now,
            speed_window,
            default_action: HashMap::new(),
        }
    }

    /// For a program that works for the job: `read` bytes are behind it, `group` is its process group
    fn tick(&mut self, read: u64, group: i32) -> bool {
        self.done_bytes = (self.base + read).min(self.total_bytes);
        if self.job.paused.load(Ordering::Relaxed) && !self.cancelled() {
            // SAFETY: only signals the group of our own running child
            unsafe { libc::kill(-group, libc::SIGSTOP) };
            let stop = self.wait_if_paused("");
            unsafe { libc::kill(-group, libc::SIGCONT) };
            return stop;
        }
        self.emit("", false);
        self.cancelled()
    }

    fn cancelled(&self) -> bool {
        self.job.cancel.load(Ordering::Relaxed)
    }

    /// Blocks while the job is paused; returns `true` if the job was cancelled while waiting.
    fn wait_if_paused(&mut self, current: &str) -> bool {
        if self.cancelled() {
            return true;
        }
        if !self.job.paused.load(Ordering::Relaxed) {
            return false;
        }
        self.emit_state(current, "paused", 0, 0);
        let (lock, cv) = &*self.job.pause_gate;
        let mut guard = lock.lock().unwrap();
        while *guard && !self.cancelled() {
            guard = cv.wait(guard).unwrap();
        }
        if self.cancelled() {
            return true;
        }
        // Reset speed window so resume doesn't show an artificial dip
        self.speed_window.clear();
        self.speed_window.push_back((Instant::now(), self.done_bytes));
        self.emit(current, true);
        false
    }

    fn compute_speed_eta(&mut self) -> (u64, u64) {
        let now = Instant::now();
        self.speed_window.push_back((now, self.done_bytes));
        while self.speed_window.len() > 2 && now.duration_since(self.speed_window.front().unwrap().0) > Duration::from_millis(1500) {
            self.speed_window.pop_front();
        }
        let Some(&(oldest_t, oldest_b)) = self.speed_window.front() else { return (0, 0) };
        let dt = now.duration_since(oldest_t).as_secs_f64();
        let speed_bps = if dt >= 0.05 && self.done_bytes >= oldest_b {
            ((self.done_bytes - oldest_b) as f64 / dt) as u64
        } else {
            0
        };
        let remaining = self.total_bytes.saturating_sub(self.done_bytes);
        let eta_secs = if speed_bps > 0 && remaining > 0 {
            remaining.div_ceil(speed_bps)
        } else {
            0
        };
        (speed_bps, eta_secs)
    }

    fn emit_state(&mut self, current: &str, state: &str, speed_bps: u64, eta_secs: u64) {
        self.last_emit = Instant::now();
        self.client.send(FileEvent::JobProgress {
            job_id: self.job_id.to_string(),
            op: self.op.to_string(),
            title: self.title.to_string(),
            dest_dir: self.dest_dir.to_string(),
            current: current.to_string(),
            done_files: self.done_files,
            total_files: self.total_files,
            done_bytes: self.done_bytes,
            total_bytes: self.total_bytes,
            speed_bps,
            eta_secs,
            state: state.to_string(),
            error: String::new(),
        });
    }

    fn emit(&mut self, current: &str, force: bool) {
        if force || self.last_emit.elapsed() >= Duration::from_millis(120) {
            let (speed_bps, eta_secs) = self.compute_speed_eta();
            self.emit_state(current, "running", speed_bps, eta_secs);
        }
    }

    fn end_cancelled(&self) -> JobEnd {
        JobEnd::Cancelled(self.done_files, self.total_files, self.done_bytes, self.total_bytes)
    }
}

impl Watch for JobCtx<'_> {
    fn wrote(&mut self, name: &str, bytes: u64) -> bool {
        self.done_bytes += bytes;
        if bytes > 0 {
            self.emit(name, false);
        }
        self.wait_if_paused(name)
    }

    fn finished(&mut self, name: &str) {
        self.done_files += 1;
        self.emit(name, false);
    }

    fn renamed(&mut self, dst: &Path) {
        scan_totals(dst, &mut self.done_files, &mut self.done_bytes);
        self.emit(&dst.file_name().unwrap_or_default().to_string_lossy(), false);
    }

    fn ask(&mut self, src: &Path, dst: &Path, kind: Kind) -> Answer {
        if let Some(a) = self.default_action.get(&kind) {
            return a.clone();
        }
        if self.cancelled() {
            return Answer::Cancel;
        }
        let (tx, rx) = oneshot::channel();
        *self.job.pending_conflict.lock().unwrap() = Some(tx);
        let src_meta = src.symlink_metadata().ok();
        let dst_meta = dst.symlink_metadata().ok();
        self.client.send(FileEvent::JobConflict {
            job_id: self.job_id.to_string(),
            src: src.display().to_string(),
            dst: dst.display().to_string(),
            src_is_dir: src_meta.as_ref().is_some_and(|m| m.is_dir()),
            dst_is_dir: dst_meta.as_ref().is_some_and(|m| m.is_dir()),
            src_size: src_meta.as_ref().map(|m| m.len()).unwrap_or(0),
            src_mtime: src_meta.as_ref().map(|m| m.mtime()).unwrap_or(0),
            dst_size: dst_meta.as_ref().map(|m| m.len()).unwrap_or(0),
            dst_mtime: dst_meta.as_ref().map(|m| m.mtime()).unwrap_or(0),
        });
        let Ok(ans) = rx.blocking_recv() else { return Answer::Cancel };
        let answer = match ans.action.as_str() {
            "overwrite" => Answer::Replace,
            "skip" => Answer::Skip,
            "rename" => Answer::Rename(validate_name(&ans.new_name).ok().map(str::to_string)),
            _ => Answer::Cancel,
        };
        if ans.apply_all && matches!(answer, Answer::Replace | Answer::Skip | Answer::Rename(None)) {
            self.default_action.insert(kind, answer.clone());
        }
        answer
    }
}

fn scan_totals(path: &Path, files: &mut u64, bytes: &mut u64) {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        *files += 1;
        *bytes += meta.len();
        return;
    }
    if let Ok(rd) = std::fs::read_dir(path) {
        for entry in rd.flatten() {
            scan_totals(&entry.path(), files, bytes);
        }
    }
}

fn is_descendant(parent: &Path, maybe_child: &Path) -> bool {
    let p = std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    let c = std::fs::canonicalize(maybe_child).unwrap_or_else(|_| maybe_child.to_path_buf());
    c.starts_with(&p)
}

#[allow(clippy::too_many_arguments)]
fn run_job(
    job_id: &str,
    op: &str,
    title: &str,
    sources: &[String],
    dest_dir: &str,
    client: &Client<FileEvent>,
    job: &RunningJob,
    moved_pairs: &mut Vec<(String, String)>,
) -> Result<JobEnd, String> {
    let dest = fs::expand_tilde(dest_dir);
    if !dest.is_dir() {
        return Err(fs::say("This is not a folder", ""));
    }
    if fs::is_system_readonly_dir(&dest) {
        return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
    }
    let is_move = op == "move";
    let src_paths: Vec<PathBuf> = sources.iter().map(|s| fs::expand_tilde(s)).collect();
    if is_move {
        for s in &src_paths {
            guard_not_protected(s)?;
        }
    }

    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    for s in &src_paths {
        scan_totals(s, &mut total_files, &mut total_bytes);
    }

    let mut ctx = JobCtx::new(job_id, op, title, dest_dir, client, job, total_files, total_bytes);
    ctx.emit("", true);

    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let dest_real = real(&dest);
    let mut placer = Placer::new(&mut ctx, is_move);
    let mut res = Ok(true);
    for src in &src_paths {
        let Some(name) = src.file_name().and_then(|n| n.to_str()) else { continue };
        let mut target = dest.join(name);
        // a link to a folder is only a link: it may go anywhere
        if src.symlink_metadata().is_ok_and(|m| m.is_dir()) && is_descendant(src, &dest) {
            res = Err(fs::say("“{name}” cannot be put into itself", &name));
            break;
        }
        // Same-folder copy -> auto-create unique name without conflict prompt
        if src.parent().is_some_and(|p| real(p) == dest_real) {
            if is_move {
                continue;
            }
            target = unique_dest(&dest, name);
        }
        res = placer.put(src, &target);
        if res != Ok(true) {
            break;
        }
    }
    moved_pairs.append(&mut placer.done);
    drop(placer);
    Ok(if res? { JobEnd::Done(ctx.done_files, ctx.done_bytes) } else { ctx.end_cancelled() })
}

/// A folder new files may go into
fn target(dir: &str) -> Result<PathBuf, Fail> {
    let dest = fs::expand_tilde(dir);
    if fs::is_system_readonly_dir(&dest) {
        return Err(Fail::Other(tr("System folder or partition is protected")));
    }
    Ok(dest)
}

/// Things are made aside first: nothing half-done under a real name
fn aside(dest: &Path) -> Result<Scratch, Fail> {
    let dir = Scratch(copy::temp_in(dest));
    std::fs::create_dir(&dir.0).map_err(|e| copy::about(dest, e))?;
    Ok(dir)
}

fn extract_whole(ctx: &mut JobCtx, made: &mut Vec<String>, path: &str, dest_dir: &str, into_subdir: bool) -> Result<bool, Fail> {
    let dest = target(dest_dir)?;
    let file = archive::file_of(path, &mut |n, g| ctx.tick(n, g))?;
    ctx.total_bytes = std::fs::metadata(&file).map_err(|e| copy::about(&file, e))?.len();
    let dir = aside(&dest)?;
    archive::unpack(&file, &[], &dir.0, &mut |n, g| ctx.tick(n, g))?;
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let list = copy::children(&dir.0)?;
    if into_subdir {
        // one folder or one file does not need another folder around it
        let one = list.first().filter(|_| list.len() == 1);
        let (from, to) = match one {
            Some(f) => (f.clone(), f.file_name().unwrap_or_default().to_string_lossy().into_owned()),
            None => (dir.0.clone(), archive::stem(&name).to_string()),
        };
        let dst = unique_dest(&dest, &to);
        copy::move_any(&from, &dst)?;
        made.push(dst.display().to_string());
        return Ok(true);
    }
    settle(ctx, made, list, &dest)
}

/// Files already there are asked about
fn settle(ctx: &mut JobCtx, made: &mut Vec<String>, list: Vec<PathBuf>, dest: &Path) -> Result<bool, Fail> {
    let mut placer = Placer::new(ctx, true);
    let mut res = Ok(true);
    for c in list {
        res = placer.put(&c, &dest.join(c.file_name().unwrap_or_default()));
        if res != Ok(true) {
            break;
        }
    }
    made.extend(std::mem::take(&mut placer.done).into_iter().map(|(_, dst)| dst));
    Ok(res?)
}

fn extract_some(ctx: &mut JobCtx, made: &mut Vec<String>, paths: &[String], dest_dir: &str) -> Result<bool, Fail> {
    let dest = target(dest_dir)?;
    let mut by_archive: Vec<(PathBuf, Vec<String>)> = vec![];
    for p in paths {
        let Some(at) = archive::at(p, false, &mut |n, g| ctx.tick(n, g)) else {
            return Err(Fail::Other(tr("Files from an archive and ordinary files cannot be copied together")));
        };
        let at = at?;
        match by_archive.iter_mut().find(|(f, _)| *f == at.file) {
            Some((_, names)) => names.push(at.inner),
            None => by_archive.push((at.file, vec![at.inner])),
        }
    }
    let dir = aside(&dest)?;
    for (i, (file, names)) in by_archive.iter().enumerate() {
        ctx.total_bytes = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
        let part = dir.0.join(i.to_string());
        std::fs::create_dir(&part)?;
        archive::unpack(file, names, &part, &mut |n, g| ctx.tick(n, g))?;
        let list = names.iter().map(|n| archive::unpacked(&part, n)).collect::<Result<_, _>>()?;
        if !settle(ctx, made, list, &dest)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Pack into `to` or, when it is taken, the next free name
pub fn pack(paths: &[PathBuf], to: &Path, format: &str, tick: &mut archive::Tick) -> Result<PathBuf, Fail> {
    let dest = target(&to.parent().unwrap_or(Path::new("/")).display().to_string())?;
    let dir = aside(&dest)?;
    let part = dir.0.join("a");
    archive::pack(paths, &part, format, tick)?;
    let dst = unique_dest(&dest, &to.file_name().unwrap_or_default().to_string_lossy());
    copy::rename_new(&part, &dst).map_err(|e| copy::about(&dst, e))?;
    Ok(dst)
}

fn convert(ctx: &mut JobCtx, made: &mut Vec<String>, paths: &[String], format: &str, dest_dir: &str) -> Result<bool, Fail> {
    let dest = target(dest_dir)?;
    let paths: Vec<PathBuf> = paths.iter().map(|p| fs::expand_tilde(p)).collect();
    let table = convert::table();
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let mut groups: Vec<(&convert::Converter, Vec<PathBuf>)> = vec![];
    for p in &paths {
        let way = convert::way(&table, p, format).ok_or_else(|| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            Fail::Other(tr("{name}: cannot be converted to {format}").replace("{name}", &name).replace("{format}", format))
        })?;
        match groups.last_mut().filter(|(w, _)| way.join && std::ptr::eq(*w, way)) {
            Some((_, all)) => all.push(p.clone()),
            None => groups.push((way, vec![p.clone()])),
        }
    }
    (ctx.total_files, ctx.total_bytes) = (paths.len() as u64, paths.iter().map(|p| size(p)).sum());
    for (way, from) in groups {
        let dir = aside(&dest)?;
        let stem = from[0].file_stem().unwrap_or_default().to_string_lossy().into_owned();
        convert::run(way, &from, &dir.0, &stem, &mut |n, g| ctx.tick(n, g))?;
        let list = copy::children(&dir.0)?;
        // several files out of one (the pages of a document) get a folder
        let (src, name) = match &list[..] {
            [] => return Err(Fail::Other(tr("Nothing came out of the conversion"))),
            [one] => (one.clone(), format!("{stem}.{format}")),
            _ => (dir.0.clone(), stem),
        };
        let dst = unique_dest(&dest, &name);
        copy::rename_new(&src, &dst).map_err(|e| copy::about(&dst, e))?;
        made.push(dst.display().to_string());
        ctx.base += from.iter().map(|p| size(p)).sum::<u64>();
        ctx.done_files += from.len() as u64;
        if ctx.cancelled() {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(label: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("kvarts-filed-ops-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn folder_size_is_counted_to_the_end_and_only_real_space() {
        let dir = tmpdir("props");
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/b/f"), vec![0; 1000]).unwrap();
        std::fs::hard_link(dir.join("a/b/f"), dir.join("a/same")).unwrap();
        std::os::unix::fs::symlink("/usr", dir.join("a/link")).unwrap();
        let mut seen = vec![];
        props_of(&dir.display().to_string(), |p| { seen.push(p.clone()); true }).unwrap();
        assert!(seen[0].counting && seen[0].item_count == 0, "the window opens before the counting");
        let last = seen.last().unwrap();
        assert_eq!((last.counting, last.total_size, last.item_count), (false, 1000, 5));

        let mut n = 0;
        props_of(&dir.display().to_string(), |_| { n += 1; false }).unwrap();
        assert_eq!(n, 1, "closed window: nothing is counted");
        let _ = std::fs::remove_dir_all(&dir);

        let mut proc = vec![];
        props_of("/proc", |p| { proc.push(p.clone()); true }).unwrap();
        assert_eq!((proc.len(), proc[0].virtual_fs, proc[0].counting, proc[0].total_size), (1, true, false, 0));
    }

    #[test]
    fn a_wide_and_deep_folder_is_counted_whole_by_all_threads() {
        let dir = tmpdir("wide");
        for i in 0..60 {
            let sub = dir.join(format!("{i}/a/b/c/d/e/f/g/h/i"));
            std::fs::create_dir_all(&sub).unwrap();
            for f in 0..10 {
                std::fs::write(sub.join(f.to_string()), [0; 7]).unwrap();
            }
        }
        let mut last = FileProps::default();
        props_of(&dir.display().to_string(), |p| { last = p.clone(); true }).unwrap();
        assert_eq!((last.counting, last.total_size, last.item_count), (false, 60 * 10 * 7, 60 * 10 + 60 * 10));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Counts a real folder: KVARTS_COUNT=/usr cargo test -- --ignored count_live --nocapture
    #[test]
    #[ignore]
    fn count_live() {
        let t = Instant::now();
        let (mut n, mut last) = (0, FileProps::default());
        props_of(&std::env::var("KVARTS_COUNT").unwrap(), |p| { n += 1; last = p.clone(); true }).unwrap();
        println!("{} bytes, {} items, {} unreadable, {n} reports, {:?}", last.total_size, last.item_count, last.unreadable, t.elapsed());
    }

    #[test]
    fn rename_and_unique_dest_work() {
        let dir = tmpdir("rename");
        let a = dir.join("hello.txt");
        std::fs::write(&a, "abc").unwrap();
        let renamed = rename(&a.display().to_string(), "world.txt").unwrap();
        assert_eq!(PathBuf::from(&renamed), dir.join("world.txt"));
        assert!(!a.exists());
        assert!(PathBuf::from(&renamed).exists());
        assert_eq!(unique_dest(&dir, "world.txt"), dir.join("world (1).txt"));
        assert!(rename(&renamed, "../bad").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_permanent_removes_file_and_dir() {
        let dir = tmpdir("del");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("f.txt"), "1").unwrap();
        delete_permanent(&[sub.display().to_string()]).unwrap();
        assert!(!sub.exists());
        assert!(delete_permanent(&["/".to_string()]).is_err());
        assert!(delete_permanent(&["/usr".to_string()]).is_err());
        assert!(delete_permanent(&["/etc".to_string()]).is_err());
        assert!(trash::trash(&["/boot".to_string()]).1.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn touch_archive_and_batch_rename_work() {
        let tpl = |t: &str| Renaming { template: t.into(), start: 1, ..Renaming::default() };
        let rep = |a: &str, b: &str| Renaming { find: a.into(), replace: b.into(), ..Renaming::default() };
        let dir = tmpdir("phase5");
        let f1 = touch(&dir.display().to_string(), "a_01.txt").unwrap();
        let f2 = touch(&dir.display().to_string(), "a_02.txt").unwrap();
        std::fs::write(&f1, "hello").unwrap();
        std::fs::write(&f2, "world").unwrap();

        let tar_dst = dir.join("pack.tar.gz").display().to_string();
        let made = pack(&[f1.clone().into(), f2.clone().into()], Path::new(&tar_dst), "tar.gz", &mut |_, _| false).unwrap();
        let out = dir.join("out");
        std::fs::create_dir(&out).unwrap();
        archive::unpack(&made, &[], &out, &mut |_, _| false).unwrap();
        assert!(out.join("a_01.txt").is_file() && out.join("a_02.txt").is_file());

        let n = batch_rename(&[f1, f2], &tpl("item_{n}")).unwrap();
        assert_eq!(n.len(), 2);
        assert!(dir.join("item_1.txt").is_file());
        assert!(dir.join("item_2.txt").is_file());
        // each takes the name the next one gives up; the result can be undone
        let two: Vec<String> = [1, 2].map(|i| dir.join(format!("item_{i}.txt")).display().to_string()).into();
        std::fs::write(&two[0], "first").unwrap();
        let done = batch_rename(&two, &rep("item_", "item_x")).and_then(|_| {
            let x: Vec<String> = [1, 2].map(|i| dir.join(format!("item_x{i}.txt")).display().to_string()).into();
            std::fs::rename(&x[0], &two[1]).unwrap();
            std::fs::rename(&x[1], dir.join("item_22.txt")).unwrap();
            batch_rename(&[two[1].clone(), dir.join("item_22.txt").display().to_string()], &rep("2", "22"))
        });
        let done = done.unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("item_22.txt")).unwrap(), "first");
        assert!(dir.join("item_2222.txt").is_file());
        assert!(apply(&UndoAction::moved(done)).error.is_none());
        assert_eq!(std::fs::read_to_string(&two[1]).unwrap(), "first");
        // two files, one name: nothing is touched
        assert!(batch_rename(&[two[1].clone(), dir.join("item_22.txt").display().to_string()], &tpl("same.txt")).is_err());
        let (names, error) = batch_names(&[two[1].clone()], &Renaming { digits: 3, start: 7, ..tpl("{n} {name}") });
        assert_eq!((names, error), (vec!["007 item_2.txt".to_string()], None));
        assert!(dir.join("item_22.txt").is_file() && !dir.join("same.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_never_replaces_a_newer_file() {
        let dir = tmpdir("undo");
        let (a, b) = (dir.join("a").display().to_string(), dir.join("b").display().to_string());
        std::fs::write(&a, "mine").unwrap();
        rename(&a, "b").unwrap();
        std::fs::write(&a, "newer").unwrap();
        let blocked = apply(&UndoAction::rename(&a, &b));
        assert!(blocked.error.is_some() && blocked.reverse.is_none());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "newer");
        // the name is free again: the same step works, and so does its reverse
        std::fs::remove_file(&a).unwrap();
        let undone = apply(&blocked.rest.unwrap());
        assert!(undone.error.is_none());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "mine");
        assert!(apply(&undone.reverse.unwrap()).error.is_none());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_keeps_dates_and_does_not_wait_for_pipes() {
        let dir = tmpdir("meta");
        let src = dir.join("src");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("f"), "x").unwrap();
        let old = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(src.join("f")).unwrap().set_modified(old).unwrap();
        let fifo = std::ffi::CString::new(src.join("pipe").display().to_string()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        std::fs::File::open(&src).unwrap().set_modified(old).unwrap();
        copy::copy_tree(&src, &dir.join("dst")).unwrap();
        for p in ["dst", "dst/f"] {
            assert_eq!(dir.join(p).metadata().unwrap().modified().unwrap(), old, "{p}");
        }
        assert!(copy::exists(&dir.join("dst/pipe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_archive_cannot_write_through_its_own_link() {
        let dir = tmpdir("evil");
        std::fs::create_dir(dir.join("outside")).unwrap();
        std::fs::create_dir(dir.join("in")).unwrap();
        let mut b = tar::Builder::new(vec![]);
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_size(0);
        b.append_link(&mut h, "l", dir.join("outside")).unwrap();
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        b.append_data(&mut h, "l/x", &b"x"[..]).unwrap();
        std::fs::write(dir.join("e.tar"), b.into_inner().unwrap()).unwrap();
        assert!(archive::unpack(&dir.join("e.tar"), &[], &dir.join("in"), &mut |_, _| false).is_err());
        assert!(!dir.join("outside/x").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expand_mime_types_inherits_text_plain() {
        let expanded = expand_mime_types("text/x-shellscript");
        assert!(expanded.iter().any(|m| m == "text/x-shellscript"));
        assert!(expanded.iter().any(|m| m == "text/plain"));
    }

    #[test]
    fn open_with_list_returns_recommended_and_all_apps() {
        let dir = tmpdir("openwith");
        let f = dir.join("script.sh");
        std::fs::write(&f, "#!/bin/sh\necho hi\n").unwrap();
        let (mime, apps) = open_with_list(&f.display().to_string());
        assert!(!mime.is_empty());
        assert!(!apps.is_empty(), "should return installed applications even if none match exact mime");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_make_link_and_list_subdirs_work() {
        let dir = tmpdir("dup_link");
        let f = dir.join("note.txt");
        std::fs::write(&f, "hello").unwrap();
        let sub = dir.join("alpha");
        std::fs::create_dir(&sub).unwrap();
        let hidden = dir.join(".secret");
        std::fs::create_dir(&hidden).unwrap();

        let created = duplicate(&[f.display().to_string()]).unwrap();
        assert_eq!(created.len(), 1);
        assert!(PathBuf::from(&created[0]).is_file());
        assert_ne!(PathBuf::from(&created[0]), f);

        let link = make_link(&f.display().to_string(), &dir.display().to_string()).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());

        let subdirs = crate::fs::list_subdirs(&dir.display().to_string());
        assert_eq!(subdirs, vec!["alpha".to_string()]);

        let (sha256, md5) = file_hash(&f.display().to_string()).unwrap();
        assert_eq!(sha256.len(), 64);
        assert!(!md5.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
