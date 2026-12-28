//! Filesystem browsing, filtering, sorting, places, bookmarks, mkdir, stat, and lightweight inotify watch.
use crate::{
    archive::{self, Fail},
    walk,
};
use kvarts_proto::{FileEntry, FileFilter, Narrow, PlaceItem};
use std::{
    cmp::Ordering,
    collections::HashSet,
    ffi::CString,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering},
        Arc, Mutex,
    },
    time::{Duration, Instant, UNIX_EPOCH},
};

/// Upper bound per directory listing so a 100k-entry folder never stalls QML
pub const MAX_ENTRIES: usize = 5000;

pub fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// A message in the user's language; `{name}` in it is `name`
pub fn say(id: &str, name: &str) -> String {
    kvarts_config::i18n::tr(id).replace("{name}", name)
}

/// What went wrong with a file, in the user's language
pub fn why(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    let tr = kvarts_config::i18n::tr;
    match e.kind() {
        K::PermissionDenied => tr("No permission for this"),
        K::NotFound => tr("There is no such file or folder"),
        K::AlreadyExists => tr("This name is already taken"),
        K::StorageFull | K::QuotaExceeded => tr("There is no room left on the disk"),
        K::ReadOnlyFilesystem => tr("The disk can only be read"),
        K::NotADirectory => tr("This is not a folder"),
        K::DirectoryNotEmpty => tr("The folder is not empty"),
        _ => e.to_string(),
    }
}

pub fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        return home_dir();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}

/// Classify a file by extension into `(kind, mime, freedesktop_icon)`
pub fn classify(ext: &str, is_dir: bool) -> (&'static str, &'static str, &'static str) {
    if is_dir {
        return ("dir", "inode/directory", "folder");
    }
    match ext {
        "png" => ("image", "image/png", "image-x-generic"),
        "jpg" | "jpeg" => ("image", "image/jpeg", "image-x-generic"),
        "webp" => ("image", "image/webp", "image-x-generic"),
        "svg" => ("image", "image/svg+xml", "image-x-generic"),
        "gif" => ("image", "image/gif", "image-x-generic"),
        "bmp" => ("image", "image/bmp", "image-x-generic"),
        "avif" => ("image", "image/avif", "image-x-generic"),
        "jxl" => ("image", "image/jxl", "image-x-generic"),
        "ico" => ("image", "image/x-icon", "image-x-generic"),
        "tif" | "tiff" => ("image", "image/tiff", "image-x-generic"),

        "mp4" | "m4v" => ("video", "video/mp4", "video-x-generic"),
        "mkv" => ("video", "video/x-matroska", "video-x-generic"),
        "webm" => ("video", "video/webm", "video-x-generic"),
        "mov" => ("video", "video/quicktime", "video-x-generic"),
        "avi" => ("video", "video/x-msvideo", "video-x-generic"),
        "ogv" => ("video", "video/ogg", "video-x-generic"),
        "flv" | "wmv" | "mts" | "m2ts" => ("video", "video/mp4", "video-x-generic"),

        "mp3" => ("audio", "audio/mpeg", "audio-x-generic"),
        "flac" => ("audio", "audio/flac", "audio-x-generic"),
        "ogg" | "oga" => ("audio", "audio/ogg", "audio-x-generic"),
        "opus" => ("audio", "audio/opus", "audio-x-generic"),
        "wav" => ("audio", "audio/wav", "audio-x-generic"),
        "m4a" | "aac" => ("audio", "audio/mp4", "audio-x-generic"),
        "wma" | "aiff" => ("audio", "audio/x-generic", "audio-x-generic"),

        "zip" => ("archive", "application/zip", "package-x-generic"),
        "tar" => ("archive", "application/x-tar", "package-x-generic"),
        "gz" | "tgz" => ("archive", "application/gzip", "package-x-generic"),
        "xz" | "txz" => ("archive", "application/x-xz", "package-x-generic"),
        "zst" => ("archive", "application/zstd", "package-x-generic"),
        "bz2" => ("archive", "application/x-bzip2", "package-x-generic"),
        "7z" => ("archive", "application/x-7z-compressed", "package-x-generic"),
        "rar" => ("archive", "application/vnd.rar", "package-x-generic"),
        "tbz" | "tbz2" => ("archive", "application/x-bzip2-compressed-tar", "package-x-generic"),
        "tzst" => ("archive", "application/x-zstd-compressed-tar", "package-x-generic"),
        "lz4" => ("archive", "application/x-lz4", "package-x-generic"),
        "lz" => ("archive", "application/x-lzip", "package-x-generic"),
        "lzma" => ("archive", "application/x-lzma", "package-x-generic"),
        "cab" => ("archive", "application/vnd.ms-cab-compressed", "package-x-generic"),
        "lha" | "lzh" => ("archive", "application/x-lha", "package-x-generic"),
        "cpio" => ("archive", "application/x-cpio", "package-x-generic"),

        "txt" | "md" | "rs" | "qml" | "js" | "ts" | "py" | "c" | "cpp" | "h" | "hpp" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "css" | "sh" | "bash" | "zsh" | "fish" | "conf" | "ini" | "log" | "csv" | "colors" | "slint" => {
            ("text", "text/plain", "text-x-generic")
        }
        "pdf" => ("file", "application/pdf", "application-pdf"),
        _ => ("file", "application/octet-stream", "text-x-generic"),
    }
}

/// Simple case-insensitive glob match supporting `*` and `?`
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut match_ti) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            match_ti = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            match_ti += 1;
            ti = match_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn matches_filter(filter: &FileFilter, name: &str, mime: &str) -> bool {
    if filter.patterns.is_empty() && filter.mimes.is_empty() {
        return true;
    }
    for pat in &filter.patterns {
        if pat == "*" || pat == "*.*" || glob_match(pat, name) {
            return true;
        }
    }
    for m in &filter.mimes {
        if m == "*" || m == "*/*" || m.eq_ignore_ascii_case(mime) {
            return true;
        }
        if let Some(prefix) = m.strip_suffix("/*")
            && mime.len() > prefix.len() && mime[..prefix.len()].eq_ignore_ascii_case(prefix) && mime.as_bytes()[prefix.len()] == b'/' {
                return true;
            }
    }
    false
}

const SYSTEM_TOP_DIRS: [&str; 17] = [
    "/bin", "/boot", "/dev", "/etc", "/home", "/lib", "/lib64", "/mnt", "/opt", "/proc", "/root", "/run", "/sbin", "/srv", "/sys", "/tmp", "/usr",
];

const SYSTEM_RO_PREFIXES: [&str; 12] = [
    "/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/proc", "/root", "/sbin", "/sys", "/usr", "/var",
];

/// True if `path` is a critical system directory, mount point, or home root that must never be
/// deleted, trashed, renamed, or moved.
pub fn is_protected_path(path: &Path) -> bool {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = canon.to_string_lossy();
    let trimmed = if s.len() > 1 { s.trim_end_matches('/') } else { s.as_ref() };
    if trimmed == "/" || trimmed == "/var" {
        return true;
    }
    if SYSTEM_TOP_DIRS.contains(&trimmed) {
        return true;
    }
    for prefix in SYSTEM_RO_PREFIXES {
        if trimmed == prefix || trimmed.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    let home = home_dir();
    let home_s = home.to_string_lossy();
    let home_trim = home_s.trim_end_matches('/');
    if trimmed == home_trim
        || trimmed == format!("{home_trim}/.config")
        || trimmed == format!("{home_trim}/.local")
        || trimmed == format!("{home_trim}/.local/share")
        || trimmed == format!("{home_trim}/.local/share/Trash")
        || trimmed == format!("{home_trim}/.local/share/Trash/files")
        || trimmed == format!("{home_trim}/.local/share/Trash/info")
    {
        return true;
    }
    // Protect active mount point roots themselves
    for (_, mp, _) in list_mounts() {
        if mp == canon {
            return true;
        }
    }
    false
}

/// True if `dir` is a system/read-only directory where mutations should be blocked in the UI.
pub fn is_system_readonly_dir(dir: &Path) -> bool {
    let canon = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let s = canon.to_string_lossy();
    let trimmed = if s.len() > 1 { s.trim_end_matches('/') } else { s.as_ref() };
    if trimmed == "/" || trimmed == "/home" {
        return true;
    }
    for prefix in SYSTEM_RO_PREFIXES {
        if trimmed == prefix || trimmed.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    let writable = CString::new(canon.as_os_str().as_bytes())
        .ok()
        .is_some_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 });
    !writable
}

pub struct BrowseArgs {
    pub dir: String,
    pub query: String,
    pub filter: Option<FileFilter>,
    pub only_dirs: bool,
    pub show_hidden: bool,
    pub sort: String,
    pub sort_desc: bool,
    pub dirs_first: bool,
    pub recursive: bool,
    /// a path may lead into an archive
    pub archives: bool,
    pub narrow: Narrow,
}

impl BrowseArgs {
    fn wanted(&self, is_dir: bool, size: u64, mtime: i64) -> bool {
        let n = &self.narrow;
        (n.since == 0 || mtime >= n.since)
            && (n.until == 0 || mtime < n.until)
            && (n.least == 0 || !is_dir && size >= n.least)
            && (n.most == 0 || !is_dir && size <= n.most)
    }
}

#[derive(Default)]
pub struct BrowseOut {
    pub dir: String,
    /// the path asked for was this file in `dir`; empty = it was a folder
    pub select: String,
    pub entries: Vec<FileEntry>,
    pub total: usize,
    pub truncated: bool,
    pub error: String,
    pub protected: bool,
    pub aborted: bool,
    /// the search still goes on
    pub partial: bool,
    pub archive: String,
    /// the archive that needs a password, and whether the one given was wrong
    pub locked: Option<(PathBuf, bool)>,
}

fn push_entry(path: PathBuf, display_name: String, hidden: bool, args: &BrowseArgs, entries: &mut Vec<FileEntry>) {
    let lmeta = std::fs::symlink_metadata(&path).ok();
    let is_symlink = lmeta.as_ref().is_some_and(|m| m.file_type().is_symlink());
    // Avoid a second stat() syscall for the 99% non-symlink case
    let meta = if is_symlink { std::fs::metadata(&path).ok().or(lmeta) } else { lmeta };
    let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
    if args.only_dirs && !is_dir {
        return;
    }
    let ext = if is_dir {
        String::new()
    } else {
        path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
    };
    let (kind, mime, icon) = classify(&ext, is_dir);
    if !is_dir
        && let Some(f) = &args.filter
        && !matches_filter(f, &display_name, mime)
    {
        return;
    }
    let size = if is_dir { 0 } else { meta.as_ref().map(|m| m.len()).unwrap_or(0) };
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if !args.wanted(is_dir, size, mtime) {
        return;
    }
    let tags = crate::marks::tags(&path);
    let thumb = if matches!(kind, "image" | "video") {
        if ext == "svg" {
            path.to_str().unwrap_or("").to_string()
        } else {
            crate::thumbs::any_cached_thumb(&path, mtime)
        }
    } else {
        String::new()
    };
    entries.push(FileEntry {
        name: display_name,
        path: path.display().to_string(),
        kind: kind.into(),
        is_dir,
        is_symlink,
        hidden,
        size,
        mtime,
        ext,
        mime: mime.into(),
        icon: icon.into(),
        thumb,
        tags,
    });
}

/// Whether a file name has the lower-case `q` in it, whatever the case of its letters
fn name_has(name: &str, q: &str) -> bool {
    if q.is_ascii() && name.is_ascii() {
        // the usual name: no copy of it is made
        return q.is_empty() || name.as_bytes().windows(q.len()).any(|w| w.eq_ignore_ascii_case(q.as_bytes()));
    }
    name.to_lowercase().contains(q)
}

/// Looks through everything below `roots` with several threads, near folders first, until `MAX_ENTRIES` are found.
/// `found` gets what there is so far, seldom enough to be cheap. None = a newer request took over.
fn search(roots: &[PathBuf], q: &str, args: &BrowseArgs, cancel: Option<(&Arc<AtomicU64>, u64)>, found: &mut dyn FnMut(&[FileEntry])) -> Option<Vec<FileEntry>> {
    let superseded = || cancel.is_some_and(|(latest, mine)| latest.load(AtomicOrdering::Relaxed) != mine);
    let all = Mutex::new(Vec::new());
    let dirs = roots.iter().map(|r| walk::Dir { path: r.clone(), depth: 0, dev: 0 }).collect();
    let visit = |dir: &walk::Dir, list: std::io::Result<std::fs::ReadDir>, stop: &AtomicBool, into: &mut Vec<walk::Dir>| {
        let Ok(list) = list else { return };
        let mut mine = vec![];
        for (n, item) in list.flatten().enumerate() {
            if n % 256 == 0 && (stop.load(AtomicOrdering::Relaxed) || superseded()) {
                stop.store(true, AtomicOrdering::Relaxed);
                return;
            }
            let file_name = item.file_name();
            let name = file_name.to_string_lossy();
            let hidden = name.starts_with('.');
            if hidden && !args.show_hidden {
                continue;
            }
            if name_has(&name, q) {
                let path = item.path();
                let rel = roots.iter().find_map(|r| path.strip_prefix(r).ok()).map_or_else(|| name.to_string(), |p| p.display().to_string());
                push_entry(path, rel, hidden, args, &mut mine);
            }
            if item.file_type().is_ok_and(|t| t.is_dir()) {
                let path = item.path();
                if !["/proc", "/sys", "/dev"].iter().any(|p| path == Path::new(p)) {
                    into.push(walk::Dir { path, depth: dir.depth + 1, dev: 0 });
                }
            }
        }
        if !mine.is_empty() {
            let mut all = all.lock().unwrap();
            all.append(&mut mine);
            if all.len() >= MAX_ENTRIES {
                stop.store(true, AtomicOrdering::Relaxed);
            }
        }
    };
    // every list is drawn anew, so they come ever more seldom
    let (start, mut next, mut shown) = (Instant::now(), Duration::from_millis(150), 0);
    walk::walk(dirs, Duration::from_millis(50), visit, || {
        if superseded() {
            return false;
        }
        if start.elapsed() >= next {
            next = start.elapsed() * 2;
            let now = all.lock().unwrap().clone();
            if now.len() > shown {
                shown = now.len();
                found(&now);
            }
        }
        true
    });
    if superseded() { None } else { Some(all.into_inner().unwrap()) }
}

#[cfg(test)]
pub fn browse(args: &BrowseArgs) -> BrowseOut {
    browse_cancelable(args, None, &mut |_| {})
}

/// `partly` gets what a long search has found so far, with `partial` on
pub fn browse_cancelable(args: &BrowseArgs, cancel: Option<(&Arc<AtomicU64>, u64)>, partly: &mut dyn FnMut(BrowseOut)) -> BrowseOut {
    if let Some(out) = browse_made(args) {
        return out;
    }
    if args.archives
        && let Some(found) = archive::at(&args.dir, true, &mut |_, _| false)
    {
        return browse_archive(args, found);
    }
    let raw = if args.dir.trim().is_empty() { home_dir() } else { expand_tilde(&args.dir) };
    // a path to a file shows its folder with the file selected (a link stays where it is, not where it points)
    let file = Some(raw.components().collect::<PathBuf>()).filter(|p| std::fs::metadata(p).is_ok_and(|m| !m.is_dir()));
    let raw = file.as_ref().and_then(|f| f.parent()).map(Path::to_path_buf).unwrap_or(raw);
    let dir = std::fs::canonicalize(&raw).unwrap_or(raw);
    let select = file.as_ref().and_then(|f| f.file_name()).map(|n| dir.join(n).display().to_string()).unwrap_or_default();
    let dir_str = dir.display().to_string();
    let protected = is_system_readonly_dir(&dir);
    let rd = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) => {
            return BrowseOut { dir: dir_str, select, error: why(&e), protected, ..BrowseOut::default() };
        }
    };

    // the Trash place shows the trash of every disk
    let others = if std::fs::canonicalize(trash_files_dir()).is_ok_and(|t| t == dir) { crate::trash::other_files_dirs() } else { vec![] };

    let q = args.query.trim().to_lowercase();
    let mut entries = Vec::new();
    let everywhere = args.narrow.everywhere;
    if (everywhere || args.recursive) && (!q.is_empty() || args.narrow.picks()) {
        let roots = if everywhere { vec![home_dir()] } else { std::iter::once(dir.clone()).chain(others).collect() };
        let found = search(&roots, &q, args, cancel, &mut |now| {
            let mut entries = now.to_vec();
            sort(&mut entries, args);
            entries.truncate(MAX_ENTRIES);
            let total = entries.len();
            partly(BrowseOut { dir: dir_str.clone(), select: select.clone(), entries, total, protected, partial: true, ..BrowseOut::default() });
        });
        match found {
            Some(mut found) => {
                // the threads may have brought a little more than asked for
                sort(&mut found, args);
                found.truncate(MAX_ENTRIES);
                entries = found;
            }
            None => return BrowseOut { aborted: true, ..BrowseOut::default() },
        }
    } else {
        let more = others.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten();
        for item in rd.chain(more).flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let hidden = name.starts_with('.');
            if hidden && !args.show_hidden {
                continue;
            }
            if !q.is_empty() && !name.to_lowercase().contains(&q) {
                continue;
            }
            push_entry(item.path(), name, hidden, args, &mut entries);
        }
    }

    crate::marks::note_tagged(entries.iter().filter(|e| !e.tags.is_empty()).map(|e| e.path.clone()).collect());
    sort(&mut entries, args);
    let total = entries.len();
    let truncated = total > MAX_ENTRIES;
    if truncated {
        entries.truncate(MAX_ENTRIES);
    }

    BrowseOut { dir: dir_str, select, entries, total, truncated, protected, ..BrowseOut::default() }
}

fn sort(entries: &mut Vec<FileEntry>, args: &BrowseArgs) {
    let sort_key = args.sort.as_str();
    let desc = args.sort_desc;
    let dirs_first = args.dirs_first;
    // the lower-case names once, not at every comparison
    let mut keyed: Vec<(String, FileEntry)> = std::mem::take(entries).into_iter().map(|e| (e.name.to_lowercase(), e)).collect();
    let cmp_name = |a: &(String, FileEntry), b: &(String, FileEntry)| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name));
    keyed.sort_by(|x, y| {
        let (a, b) = (&x.1, &y.1);
        if dirs_first && a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        let ord = match sort_key {
            "mtime" => a.mtime.cmp(&b.mtime),
            "size" => a.size.cmp(&b.size),
            "kind" => a.kind.cmp(&b.kind).then_with(|| a.ext.cmp(&b.ext)),
            _ => cmp_name(x, y),
        };
        let ord = if desc { ord.reverse() } else { ord };
        ord.then_with(|| cmp_name(x, y))
    });
    entries.extend(keyed.into_iter().map(|(_, e)| e));
}

/// Folders that are lists, not places on the disk: `recent:`, and `tag:red`
fn browse_made(args: &BrowseArgs) -> Option<BrowseOut> {
    let dir = args.dir.trim();
    let paths = if dir == "recent:" { crate::marks::recent() } else { crate::marks::tagged(dir.strip_prefix("tag:")?) };
    let q = args.query.trim().to_lowercase();
    let mut entries = vec![];
    for p in paths {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if q.is_empty() || name.to_lowercase().contains(&q) {
            let hidden = name.starts_with('.');
            push_entry(p, name, hidden, args, &mut entries);
        }
    }
    // the last opened first, until another order is asked for
    if args.sort != "recent" {
        sort(&mut entries, args);
    }
    let total = entries.len();
    Some(BrowseOut { dir: dir.into(), entries, total, protected: true, ..BrowseOut::default() })
}

/// The same for a folder in an archive
fn browse_archive(args: &BrowseArgs, found: Result<archive::At, Fail>) -> BrowseOut {
    let asked = expand_tilde(&args.dir).components().collect::<PathBuf>().display().to_string();
    let mut at = match found {
        Ok(at) => at,
        Err(e) => {
            let archive = archive::split(Path::new(&asked)).map(|(f, _)| f.display().to_string()).unwrap_or_default();
            let locked = if let Fail::Locked { archive, wrong } = &e { Some((archive.clone(), *wrong)) } else { None };
            return BrowseOut { dir: asked, error: e.text(), protected: true, archive, locked, ..BrowseOut::default() };
        }
    };
    let mut out = BrowseOut { protected: true, archive: at.shown.display().to_string(), ..BrowseOut::default() };
    if !at.index.is_dir(&at.inner) {
        if at.index.get(&at.inner).is_some() {
            out.select = at.shown.join(&at.inner).display().to_string();
        } else {
            out.error = kvarts_config::i18n::tr("No such file in the archive");
        }
        at.inner = at.inner.rsplit_once('/').map(|(up, _)| up.to_string()).unwrap_or_default();
    }
    out.dir = if at.inner.is_empty() { out.archive.clone() } else { at.shown.join(&at.inner).display().to_string() };
    out.entries = archive::list(&at, &args.query, args.recursive || args.narrow.everywhere, args.show_hidden);
    out.entries.retain(|e| args.wanted(e.is_dir, e.size, e.mtime));
    out.entries.retain(|e| if e.is_dir { true } else { !args.only_dirs && args.filter.as_ref().is_none_or(|f| matches_filter(f, &e.name, &e.mime)) });
    sort(&mut out.entries, args);
    out.total = out.entries.len();
    out.truncated = out.total > MAX_ENTRIES;
    out.entries.truncate(MAX_ENTRIES);
    out
}

fn cmp_name(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// XDG standard directories, user bookmarks, and mounted volumes.
pub fn places() -> Vec<PlaceItem> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let home = home_dir();

    let mut push_unique = |name: String, path: PathBuf, icon: &str, group: &str, removable: bool| {
        if !path.is_dir() {
            return;
        }
        let s = path.display().to_string();
        if group != "bookmark" && !seen.insert(s.clone()) {
            return;
        }
        let (df, dt) = if group == "mount" { disk_free(&s) } else { (0, 0) };
        out.push(PlaceItem {
            name,
            path: s,
            icon: icon.into(),
            group: group.into(),
            removable,
            device: String::new(),
            mounted: true,
            disk_free: df,
            disk_total: dt,
        });
    };

    push_unique(kvarts_config::i18n::tr("Home"), home.clone(), "user-home", "xdg", false);

    // Parse ~/.config/user-dirs.dirs
    let xdg = parse_user_dirs(&home);
    for (key, fallback_dir, default_name, icon) in [
        ("XDG_DESKTOP_DIR", "Desktop", "Desktop", "user-desktop"),
        ("XDG_DOWNLOAD_DIR", "Downloads", "Downloads", "folder-download"),
        ("XDG_DOCUMENTS_DIR", "Documents", "Documents", "folder-documents"),
        ("XDG_PICTURES_DIR", "Pictures", "Pictures", "folder-pictures"),
        ("XDG_VIDEOS_DIR", "Videos", "Videos", "folder-videos"),
        ("XDG_MUSIC_DIR", "Music", "Music", "folder-music"),
    ] {
        let p = xdg.get(key).cloned().unwrap_or_else(|| home.join(fallback_dir));
        let label = p.file_name().and_then(|n| n.to_str()).unwrap_or(default_name).to_string();
        push_unique(label, p, icon, "xdg", false);
    }

    // Kvarts bookmarks + GTK bookmarks
    let mut bm_seen: HashSet<String> = HashSet::new();
    for (label, path) in load_kvarts_bookmarks().into_iter().chain(load_gtk_bookmarks(&home)) {
        let s = path.display().to_string();
        if path.is_dir() && bm_seen.insert(s) {
            push_unique(label, path, "folder-bookmark", "bookmark", true);
        }
    }

    // FreeDesktop Trash (ensured on demand for file-manager sidebar)
    let trash_files = trash_files_dir();
    let _ = std::fs::create_dir_all(&trash_files);
    push_unique(kvarts_config::i18n::tr("Trash"), trash_files, "user-trash", "trash", false);

    // Root + UDisks2 volumes (mounted & unmounted) + fallback /proc/mounts
    push_unique(kvarts_config::i18n::tr("Root"), PathBuf::from("/"), "drive-harddisk", "mount", false);
    drop(push_unique);
    let mut udisks_mps: HashSet<String> = HashSet::new();
    for dev in crate::udisks::list_devices() {
        if dev.mounted && !dev.mount_point.is_empty() {
            udisks_mps.insert(dev.mount_point.clone());
            seen.insert(dev.mount_point.clone());
        }
        let (df, dt) = if dev.mounted && !dev.mount_point.is_empty() { disk_free(&dev.mount_point) } else { (0, 0) };
        out.push(PlaceItem {
            name: dev.label,
            path: dev.mount_point,
            icon: if dev.removable { "drive-removable-media" } else { "drive-harddisk" }.into(),
            group: "mount".into(),
            removable: dev.removable,
            device: dev.object_path,
            mounted: dev.mounted,
            disk_free: df,
            disk_total: dt,
        });
    }
    for (label, path, removable) in list_mounts() {
        if !path.is_dir() {
            continue;
        }
        let s = path.display().to_string();
        if udisks_mps.contains(&s) || !seen.insert(s.clone()) {
            continue;
        }
        let (df, dt) = disk_free(&s);
        out.push(PlaceItem {
            name: label,
            path: s,
            icon: if removable { "drive-removable-media" } else { "drive-harddisk" }.into(),
            group: "mount".into(),
            removable,
            device: String::new(),
            mounted: true,
            disk_free: df,
            disk_total: dt,
        });
    }

    // GVfs / FUSE network & mobile mounts ($XDG_RUNTIME_DIR/gvfs/*)
    if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR")
        && !rt.is_empty()
    {
        let gvfs = PathBuf::from(rt).join("gvfs");
        if let Ok(rd) = std::fs::read_dir(&gvfs) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let s = p.display().to_string();
                if !seen.insert(s.clone()) {
                    continue;
                }
                let raw_name = entry.file_name().to_string_lossy().into_owned();
                let label = raw_name.replace(',', " · ");
                let icon = if raw_name.starts_with("mtp:") || raw_name.starts_with("gphoto2:") {
                    "phone"
                } else {
                    "folder-remote"
                };
                out.push(PlaceItem {
                    name: label,
                    path: s,
                    icon: icon.into(),
                    group: "mount".into(),
                    removable: true,
                    device: String::new(),
                    mounted: true,
                    disk_free: 0,
                    disk_total: 0,
                });
            }
        }
    }

    // Apply user's custom ordering to Places (xdg + bookmark + trash) while keeping mounts separate
    let order = load_places_order();
    if !order.is_empty() {
        let mut places_items: Vec<PlaceItem> = Vec::new();
        let mut mount_items: Vec<PlaceItem> = Vec::new();
        for item in out {
            if item.group == "mount" {
                mount_items.push(item);
            } else {
                places_items.push(item);
            }
        }
        let rank = |p: &str| -> usize { order.iter().position(|x| x == p).unwrap_or(usize::MAX) };
        places_items.sort_by_key(|item| rank(&item.path));
        places_items.extend(mount_items);
        return places_items;
    }

    out
}

fn places_order_path() -> PathBuf {
    home_dir().join(".config/kvarts/places-order")
}

fn load_places_order() -> Vec<String> {
    let Ok(s) = std::fs::read_to_string(places_order_path()) else { return Vec::new() };
    s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

pub fn save_places_order(paths: &[String]) {
    let p = places_order_path();
    if let Some(par) = p.parent() {
        let _ = std::fs::create_dir_all(par);
    }
    let body = paths.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    let _ = std::fs::write(p, if body.is_empty() { body } else { format!("{body}\n") });
}

/// List immediate non-hidden subdirectories of `dir` for breadcrumb dropdown menus.
pub fn list_subdirs(dir: &str) -> Vec<String> {
    let p = expand_tilde(dir);
    let Ok(rd) = std::fs::read_dir(&p) else { return Vec::new() };
    let mut dirs: Vec<String> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            dirs.push(name);
            if dirs.len() >= 150 {
                break;
            }
        }
    }
    dirs.sort_by(|a, b| cmp_name(a, b));
    dirs
}

pub fn xdg_dir(key: &str, fallback_sub: &str) -> PathBuf {
    let home = home_dir();
    let map = parse_user_dirs(&home);
    let p = map.get(key).cloned().unwrap_or_else(|| home.join(fallback_sub));
    if p.is_dir() { p } else { home }
}

fn parse_user_dirs(home: &Path) -> std::collections::HashMap<String, PathBuf> {
    let mut out = std::collections::HashMap::new();
    let cfg = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let Ok(text) = std::fs::read_to_string(cfg.join("user-dirs.dirs")) else { return out };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim().trim_matches('"');
        let p = if let Some(rest) = v.strip_prefix("$HOME/") {
            home.join(rest)
        } else if v == "$HOME" {
            home.to_path_buf()
        } else {
            PathBuf::from(v)
        };
        out.insert(k.trim().to_string(), p);
    }
    out
}

fn bookmarks_file() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home_dir().join(".local/state"));
    state.join("kvarts/file-bookmarks.json")
}

fn load_kvarts_bookmarks() -> Vec<(String, PathBuf)> {
    let Ok(text) = std::fs::read_to_string(bookmarks_file()) else { return vec![] };
    let Ok(paths) = serde_json::from_str::<Vec<String>>(&text) else { return vec![] };
    paths
        .into_iter()
        .map(PathBuf::from)
        .map(|p| {
            let label = p.file_name().and_then(|n| n.to_str()).map(str::to_string).unwrap_or_else(|| p.display().to_string());
            (label, p)
        })
        .collect()
}

pub fn update_bookmark(path: &str, add: bool) {
    let f = bookmarks_file();
    let mut list: Vec<String> = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path)).display().to_string();
    list.retain(|p| p != &canon && p != path);
    if add && Path::new(&canon).is_dir() {
        list.push(canon);
    }
    if let Some(parent) = f.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = std::fs::write(f, json);
    }
}

fn load_gtk_bookmarks(home: &Path) -> Vec<(String, PathBuf)> {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let Ok(text) = std::fs::read_to_string(cfg.join("gtk-3.0/bookmarks")) else { return vec![] };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("file://") else { continue };
        let (uri_path, label) = match rest.split_once(' ') {
            Some((u, l)) => (u, Some(l.trim().to_string())),
            None => (rest, None),
        };
        let decoded = percent_decode(uri_path);
        let p = PathBuf::from(&decoded);
        let name = label.filter(|s| !s.is_empty()).unwrap_or_else(|| p.file_name().and_then(|n| n.to_str()).unwrap_or(&decoded).to_string());
        out.push((name, p));
    }
    out
}

pub use kvarts_proto::uri::decode as percent_decode;

fn list_mounts() -> Vec<(String, PathBuf, bool)> {
    let Ok(text) = std::fs::read_to_string("/proc/mounts") else { return vec![] };
    let mut root_dev = String::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(dev), Some("/")) = (parts.next(), parts.next()) {
            root_dev = dev.to_string();
            break;
        }
    }
    let mut seen_dev: HashSet<String> = HashSet::new();
    if !root_dev.is_empty() {
        seen_dev.insert(root_dev.clone());
    }
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(dev), Some(mp), Some(fstype)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let decoded = mp.replace("\\040", " ").replace("\\011", "\t");
        // Skip system paths, Btrfs internal subvolumes, and temporary AppImage mounts
        if decoded == "/"
            || decoded == "/home"
            || decoded == "/root"
            || decoded == "/srv"
            || decoded == "/opt"
            || decoded == "/tmp"
            || decoded.starts_with("/tmp/")
            || decoded.starts_with("/boot")
            || decoded.starts_with("/proc")
            || decoded.starts_with("/sys")
            || decoded.starts_with("/dev")
            || decoded.starts_with("/var")
            || decoded.starts_with("/usr")
            || decoded.starts_with("/etc")
            || decoded.starts_with("/snap")
            || decoded.starts_with("/.snapshots")
        {
            continue;
        }
        if matches!(fstype, "proc" | "sysfs" | "devtmpfs" | "devpts" | "tmpfs" | "cgroup" | "cgroup2" | "pstore" | "bpf" | "tracefs" | "debugfs" | "securityfs" | "hugetlbfs" | "mqueue" | "configfs" | "fusectl" | "autofs" | "overlay" | "squashfs" | "ramfs" | "efivarfs" | "nsfs" | "fuse.portal" | "fuse.gvfsd-fuse" | "binfmt_misc")
            || fstype.ends_with(".AppImage")
            || dev.ends_with(".AppImage")
        {
            continue;
        }
        let removable = decoded.starts_with("/run/media/") || decoded.starts_with("/media/") || decoded.starts_with("/mnt/");
        // Skip duplicate mounts of the root device (e.g. other Btrfs subvolumes) unless explicitly under /mnt or /media
        if !removable && !seen_dev.insert(dev.to_string()) {
            continue;
        }
        let is_real_dev = dev.starts_with("/dev/") || dev.contains(':') || fstype.starts_with("fuse");
        if !removable && !is_real_dev {
            continue;
        }
        let p = PathBuf::from(&decoded);
        let label = p.file_name().and_then(|n| n.to_str()).unwrap_or(&decoded).to_string();
        out.push((label, p, removable));
    }
    out
}

pub fn mkdir(dir: &str, name: &str) -> Result<String, String> {
    let clean = name.trim();
    if clean.is_empty() || clean == "." || clean == ".." || clean.contains('/') || clean.chars().any(char::is_control) {
        return Err(say("This name cannot be used", ""));
    }
    let target = Path::new(dir).join(clean);
    std::fs::create_dir(&target).map_err(|e| why(&e))?;
    Ok(target.display().to_string())
}

pub fn stat_path(path: &str) -> (bool, bool, bool) {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).ok();
    let exists = meta.is_some();
    let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
    let writable_parent = p
        .parent()
        .filter(|par| par.is_dir())
        .and_then(|par| CString::new(par.as_os_str().as_bytes()).ok())
        .is_some_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 });
    (exists, is_dir, writable_parent)
}

pub fn trash_root() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("Trash");
    }
    home_dir().join(".local/share/Trash")
}

pub fn trash_files_dir() -> PathBuf {
    trash_root().join("files")
}

pub fn disk_free(path: &str) -> (u64, u64) {
    let p = expand_tilde(path);
    let Ok(c) = CString::new(p.as_os_str().as_bytes()) else { return (0, 0) };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return (0, 0);
    }
    let fr = st.f_frsize;
    let avail = st.f_bavail.saturating_mul(fr);
    let total = st.f_blocks.saturating_mul(fr);
    (avail, total)
}

/// Multi-directory Linux `inotify` watcher keyed by tab/dialog watch keys.
pub struct DirWatch {
    fd: i32,
    key_to_dir: std::collections::HashMap<String, String>,
    dir_to_wd: std::collections::HashMap<String, i32>,
    wd_to_dir: std::collections::HashMap<i32, String>,
    dir_refs: std::collections::HashMap<String, usize>,
}

impl DirWatch {
    pub fn new() -> Option<Self> {
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            None
        } else {
            Some(DirWatch {
                fd,
                key_to_dir: Default::default(),
                dir_to_wd: Default::default(),
                wd_to_dir: Default::default(),
                dir_refs: Default::default(),
            })
        }
    }

    pub fn raw_fd(&self) -> i32 {
        self.fd
    }

    pub fn set_watch(&mut self, key: &str, dir: &str) {
        if let Some(prev) = self.key_to_dir.get(key)
            && prev == dir
        {
            return;
        }
        if let Some(old_dir) = self.key_to_dir.remove(key) {
            self.dec_dir(&old_dir);
        }
        if dir.is_empty() {
            return;
        }
        let d = dir.to_string();
        self.key_to_dir.insert(key.to_string(), d.clone());
        let cnt = self.dir_refs.entry(d.clone()).or_insert(0);
        *cnt += 1;
        if *cnt == 1
            && let Ok(c) = CString::new(d.as_bytes())
        {
            let mask = libc::IN_CREATE
                | libc::IN_DELETE
                | libc::IN_MOVED_FROM
                | libc::IN_MOVED_TO
                | libc::IN_CLOSE_WRITE
                | libc::IN_DELETE_SELF;
            let wd = unsafe { libc::inotify_add_watch(self.fd, c.as_ptr(), mask) };
            if wd >= 0 {
                self.dir_to_wd.insert(d.clone(), wd);
                self.wd_to_dir.insert(wd, d);
            }
        }
    }

    pub fn remove_prefix(&mut self, prefix: &str) {
        let keys: Vec<String> = self.key_to_dir.keys().filter(|k| k.starts_with(prefix)).cloned().collect();
        for k in keys {
            if let Some(old_dir) = self.key_to_dir.remove(&k) {
                self.dec_dir(&old_dir);
            }
        }
    }

    fn dec_dir(&mut self, dir: &str) {
        let remove = match self.dir_refs.get_mut(dir) {
            Some(c) if *c > 1 => {
                *c -= 1;
                false
            }
            Some(_) => true,
            None => false,
        };
        if remove {
            self.dir_refs.remove(dir);
            if let Some(wd) = self.dir_to_wd.remove(dir) {
                self.wd_to_dir.remove(&wd);
                unsafe { libc::inotify_rm_watch(self.fd, wd) };
            }
        }
    }

    pub fn clear(&mut self) {
        for wd in self.wd_to_dir.keys().copied() {
            unsafe { libc::inotify_rm_watch(self.fd, wd) };
        }
        self.key_to_dir.clear();
        self.dir_to_wd.clear();
        self.wd_to_dir.clear();
        self.dir_refs.clear();
    }

    /// Drain pending inotify events; returns unique changed directory paths.
    pub fn drain_changed(&self) -> Vec<String> {
        let mut buf = [0u8; 4096];
        let mut changed: HashSet<String> = HashSet::new();
        let ev_size = std::mem::size_of::<libc::inotify_event>();
        loop {
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                break;
            }
            let n = n as usize;
            let mut off = 0;
            while off + ev_size <= n {
                let ev = unsafe { &*(buf.as_ptr().add(off) as *const libc::inotify_event) };
                if let Some(dir) = self.wd_to_dir.get(&ev.wd) {
                    changed.insert(dir.clone());
                }
                off += ev_size + ev.len as usize;
            }
        }
        changed.into_iter().collect()
    }
}

impl Drop for DirWatch {
    fn drop(&mut self) {
        self.clear();
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_and_mime_filters_match_case_insensitively() {
        assert!(glob_match("*.png", "Photo.PNG"));
        assert!(glob_match("img_??.jpg", "IMG_01.jpg"));
        assert!(!glob_match("*.png", "photo.jpg"));
        let f = FileFilter { id: "img".into(), label: "Images".into(), patterns: vec!["*.webp".into()], mimes: vec!["image/*".into()] };
        assert!(matches_filter(&f, "a.png", "image/png"));
        assert!(matches_filter(&f, "b.WEBP", "application/octet-stream"));
        assert!(!matches_filter(&f, "doc.txt", "text/plain"));
    }

    #[test]
    fn a_path_to_a_file_opens_its_folder() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-file-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("far")).unwrap();
        std::fs::write(dir.join("far/a b.txt"), b"x").unwrap();
        std::os::unix::fs::symlink(dir.join("far/a b.txt"), dir.join("link.txt")).unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let go = |p: &str| {
            let out = browse(&BrowseArgs { dir: format!("{}/{p}", dir.display()), query: String::new(), filter: None, only_dirs: false, show_hidden: false, sort: "name".into(), sort_desc: false, dirs_first: true, recursive: false, archives: false, narrow: Narrow::default() });
            let rel = |s: &str| s.strip_prefix(&dir.display().to_string()).unwrap_or(s).to_string();
            (rel(&out.dir), rel(&out.select), out.error.is_empty())
        };
        assert_eq!(go("far/a b.txt"), ("/far".into(), "/far/a b.txt".into(), true));
        assert_eq!(go("far/a b.txt/"), ("/far".into(), "/far/a b.txt".into(), true), "a slash too many");
        assert_eq!(go("link.txt"), ("".into(), "/link.txt".into(), true), "a link is shown where it is");
        assert_eq!(go("far"), ("/far".into(), "".into(), true));
        assert!(!go("far/none.txt").2, "a path that is not there is still an error");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn browse_sorts_dirs_first_and_filters() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-browse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("beta_dir")).unwrap();
        std::fs::write(dir.join("alpha.png"), b"x").unwrap();
        std::fs::write(dir.join(".secret"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"hello").unwrap();

        let out = browse(&BrowseArgs {
            dir: dir.display().to_string(),
            query: String::new(),
            filter: None,
            only_dirs: false,
            show_hidden: false,
            sort: "name".into(),
            sort_desc: false,
            dirs_first: true,
            recursive: false, archives: false, narrow: Narrow::default()
        });
        assert!(out.error.is_empty());
        let names: Vec<&str> = out.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["beta_dir", "alpha.png", "notes.txt"]);

        let img_only = browse(&BrowseArgs {
            dir: dir.display().to_string(),
            query: String::new(),
            filter: Some(FileFilter { id: "img".into(), label: "Img".into(), patterns: vec!["*.png".into()], mimes: vec![] }),
            only_dirs: false,
            show_hidden: true,
            sort: "name".into(),
            sort_desc: false,
            dirs_first: true,
            recursive: false, archives: false, narrow: Narrow::default()
        });
        let names: Vec<&str> = img_only.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["beta_dir", "alpha.png"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mkdir_rejects_traversal() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-mkdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(mkdir(&dir.display().to_string(), "../escape").is_err());
        assert!(mkdir(&dir.display().to_string(), "a/b").is_err());
        assert!(mkdir(&dir.display().to_string(), "").is_err());
        assert!(mkdir(&dir.display().to_string(), "ok-dir").is_ok());
        assert!(dir.join("ok-dir").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn large_directory_browses_quickly() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-large-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..1500 {
            std::fs::write(dir.join(format!("item_{i:04}.txt")), b"").unwrap();
        }
        let t0 = std::time::Instant::now();
        let out = browse(&BrowseArgs {
            dir: dir.display().to_string(),
            query: String::new(),
            filter: None,
            only_dirs: false,
            show_hidden: false,
            sort: "name".into(),
            sort_desc: false,
            dirs_first: true,
            recursive: false, archives: false, narrow: Narrow::default()
        });
        let took = t0.elapsed();
        assert_eq!(out.total, 1500);
        assert!(!out.truncated);
        assert!(took < std::time::Duration::from_secs(2), "browse of 1500 files took {took:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_reaches_the_deepest_folder_and_stops_when_it_is_not_needed() {
        let dir = std::env::temp_dir().join(format!("kvarts-search-{}", std::process::id()));
        let deep = dir.join("1/2/3/4/5/6/7/8/9/10/11/12");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(dir.join(".hid")).unwrap();
        for f in [deep.join("Report.TXT"), deep.join("Отчёт report"), dir.join("report"), dir.join(".hid/report"), dir.join("other")] {
            std::fs::write(f, "x").unwrap();
        }
        std::os::unix::fs::symlink(&dir, dir.join("loop")).unwrap();
        let mut args = BrowseArgs { dir: dir.display().to_string(), query: "REPORT".into(), filter: None, only_dirs: false, show_hidden: false, sort: "name".into(), sort_desc: false, dirs_first: true, recursive: true, archives: false, narrow: Narrow::default() };
        let names = |out: BrowseOut| out.entries.into_iter().map(|e| e.name).collect::<Vec<_>>();
        let found = names(browse(&args));
        assert_eq!(found, ["1/2/3/4/5/6/7/8/9/10/11/12/Report.TXT", "1/2/3/4/5/6/7/8/9/10/11/12/Отчёт report", "report"]);
        args.query = "ОТЧЁТ".into();
        assert_eq!(names(browse(&args)).len(), 1, "the case of other letters does not matter either");
        let latest = Arc::new(AtomicU64::new(2));
        assert!(browse_cancelable(&args, Some((&latest, 1)), &mut |_| {}).aborted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Searches a real folder: KVARTS_FIND=/home/me:text cargo test --release -- --ignored search_live --nocapture
    #[test]
    #[ignore]
    fn search_live() {
        let what = std::env::var("KVARTS_FIND").unwrap();
        let (dir, query) = what.split_once(':').unwrap();
        let args = BrowseArgs { dir: dir.into(), query: query.into(), filter: None, only_dirs: false, show_hidden: std::env::var_os("KVARTS_HIDDEN").is_some(), sort: "name".into(), sort_desc: false, dirs_first: true, recursive: true, archives: false, narrow: Narrow::default() };
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let out = browse(&args);
            println!("{query:?}: {} found, cut {}, {:?}", out.total, out.truncated, t.elapsed());
        }
    }
}
