//! FreeDesktop Trash. Files from other disks go to the trash of that disk (`.Trash-<uid>` at its top), so deleting
//! from a USB stick is instant and does not fill the home folder; the Trash place shows all of them together.
use crate::{copy, fs, ops};
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

struct Can {
    root: PathBuf,
    /// top of the disk: paths in its info files are relative to it. `None` for the one in the home folder.
    top: Option<PathBuf>,
}

impl Can {
    fn home() -> Can {
        Can { root: fs::trash_root(), top: None }
    }
    fn files(&self) -> PathBuf {
        self.root.join("files")
    }
    fn info(&self, name: &str) -> PathBuf {
        self.root.join("info").join(format!("{name}.trashinfo"))
    }
    fn create(&self) -> Result<(), String> {
        for d in [self.files(), self.root.join("info")] {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d).map_err(|e| copy::about(&d, e))?;
        }
        Ok(())
    }
}

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

/// `(mount point, filesystem)` of every mount
fn parse_mounts(text: &str) -> Vec<(PathBuf, String)> {
    text.lines()
        .filter_map(|l| {
            let (left, right) = l.split_once(" - ")?;
            Some((PathBuf::from(unescape(left.split(' ').nth(4)?)), right.split(' ').next()?.to_string()))
        })
        .collect()
}

/// `\040` and the like in the mount table
fn unescape(s: &str) -> String {
    ["\\040", "\\011", "\\012", "\\134"].iter().zip([" ", "\t", "\n", "\\"]).fold(s.to_string(), |s, (code, ch)| s.replace(code, ch))
}

fn mounts() -> Vec<(PathBuf, String)> {
    parse_mounts(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}

/// Only disks: a network drive may hang, and what is in tmpfs would not survive a reboot.
fn is_disk(fstype: &str) -> bool {
    matches!(fstype, "ext2" | "ext3" | "ext4" | "btrfs" | "xfs" | "f2fs" | "bcachefs" | "zfs" | "jfs" | "vfat" | "exfat" | "ntfs" | "ntfs3" | "fuseblk" | "hfsplus" | "udf")
}

fn mount_of(path: &Path, mounts: &[(PathBuf, String)]) -> Option<(PathBuf, String)> {
    // of two mounts on one point the later one is what is seen
    mounts.iter().filter(|(mp, _)| path.starts_with(mp)).max_by_key(|(mp, _)| mp.components().count()).cloned()
}

/// A trash folder is trusted only if it is a real folder of ours: anyone can put a link on a shared disk.
fn is_ours(dir: &Path) -> bool {
    dir.symlink_metadata().is_ok_and(|m| m.is_dir() && m.uid() == uid())
}

/// The places on a disk where the trash may be: the shared `.Trash/<uid>` made by an administrator, then our own.
fn roots_on(top: &Path) -> Vec<PathBuf> {
    let shared = top.join(".Trash");
    let mut v = vec![];
    if shared.symlink_metadata().is_ok_and(|m| m.is_dir() && m.mode() & 0o1000 != 0) {
        v.push(shared.join(uid().to_string()));
    }
    v.push(top.join(format!(".Trash-{}", uid())));
    v
}

/// The trash for this file: that of its own disk, or the home one when the disk cannot have any.
fn can_for(src: &Path, mounts: &[(PathBuf, String)]) -> Can {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let _ = Can::home().create();
    let home = mount_of(&real(&fs::trash_root()), mounts);
    let here = mount_of(&real(src.parent().unwrap_or(src)), mounts);
    if here != home
        && let Some((top, fstype)) = here
        && is_disk(&fstype)
    {
        for root in roots_on(&top) {
            let can = Can { root, top: Some(top.clone()) };
            if (is_ours(&can.root) || !copy::exists(&can.root)) && can.create().is_ok() && is_ours(&can.root) {
                return can;
            }
        }
    }
    Can::home()
}

/// Every trash there is now, the home one first.
fn all() -> Vec<Can> {
    let mut v = vec![Can::home()];
    for (top, fstype) in mounts() {
        if is_disk(&fstype) {
            for root in roots_on(&top) {
                if is_ours(&root) && !v.iter().any(|c| c.root == root) {
                    v.push(Can { root, top: Some(top.clone()) });
                }
            }
        }
    }
    v
}

/// The `files` folders on other disks, shown together with the home one.
pub fn other_files_dirs() -> Vec<PathBuf> {
    all().iter().skip(1).map(Can::files).collect()
}

fn now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// Reserve a name by creating its info file, which must come first and be new.
fn reserve(can: &Can, name: &str, orig: &Path) -> Result<(PathBuf, PathBuf), String> {
    let shown = match &can.top {
        // through the real path: the folder may have been reached by a link
        Some(top) => {
            let real = orig.parent().and_then(|p| p.canonicalize().ok()).map(|p| p.join(orig.file_name().unwrap_or_default()));
            real.as_deref().unwrap_or(orig).strip_prefix(top).unwrap_or(orig).to_path_buf()
        }
        None => orig.to_path_buf(),
    };
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", ops::percent_encode_path(&shown.to_string_lossy()), now());
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    // the longest name a folder takes is 255 bytes, and the info file adds ".trashinfo" to it
    let ext = if ext.len() > 64 { "" } else { ext };
    for i in 0..10_000u32 {
        let tail = if i == 0 { ext.to_string() } else { format!(" ({i}){ext}") };
        let mut keep = stem.len().min(245 - tail.len());
        while !stem.is_char_boundary(keep) {
            keep -= 1;
        }
        let n = format!("{}{tail}", &stem[..keep]);
        let (file, info) = (can.files().join(&n), can.info(&n));
        if copy::exists(&file) {
            continue;
        }
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&info) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(text.as_bytes()) {
                    let _ = std::fs::remove_file(&info);
                    return Err(copy::about(&info, e));
                }
                return Ok((file, info));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(copy::about(&info, e)),
        }
    }
    Err(copy::taken(Path::new(name)))
}

fn trash_one(raw: &str, mounts: &[(PathBuf, String)]) -> Result<Option<(String, String)>, String> {
    let src = fs::expand_tilde(raw);
    ops::guard_not_protected(&src)?;
    if !copy::exists(&src) {
        return Ok(None);
    }
    let name = src.file_name().and_then(|n| n.to_str()).ok_or("Invalid path")?;
    let mut can = can_for(&src, mounts);
    can.create()?;
    let (mut file, mut info) = reserve(&can, name, &src)?;
    let mut res = copy::rename_new(&src, &file);
    if res.is_err() && can.top.is_some() {
        // the disk has a trash but does not take this file (another subvolume, say)
        let _ = std::fs::remove_file(&info);
        can = Can::home();
        (file, info) = reserve(&can, name, &src)?;
        res = copy::rename_new(&src, &file);
    }
    if res.is_err()
        && let Err(e) = copy::move_any(&src, &file)
    {
        if !copy::exists(&file) {
            let _ = std::fs::remove_file(&info);
        }
        return Err(e);
    }
    Ok(Some((src.display().to_string(), file.display().to_string())))
}

/// Move to the Trash: `(where it was, where it is now)` of everything moved, and the first error.
pub fn trash(paths: &[String]) -> (Vec<(String, String)>, Option<String>) {
    let mounts = mounts();
    let mut moved = vec![];
    for raw in paths {
        match trash_one(raw, &mounts) {
            Ok(pair) => moved.extend(pair),
            Err(e) => return (moved, Some(e)),
        }
    }
    (moved, None)
}

/// The trash and the name in it, if this is something lying directly in a trash.
fn locate(item: &str, cans: &[Can]) -> Option<(usize, String)> {
    let p = Path::new(item);
    let name = p.file_name()?.to_str()?.to_string();
    if !item.contains('/') {
        return Some((0, name));
    }
    let dir = p.parent()?;
    let real = dir.canonicalize().ok();
    let i = cans.iter().position(|c| c.files() == dir || (real.is_some() && c.files().canonicalize().ok() == real))?;
    Some((i, name))
}

fn restore_one(item: &str, cans: &[Can]) -> Result<String, String> {
    let (i, name) = locate(item, cans).ok_or_else(|| crate::fs::say("There is no such file or folder", ""))?;
    let can = &cans[i];
    let info = can.info(&name);
    let text = std::fs::read_to_string(&info).map_err(|_| crate::fs::say("It is not known where “{name}” was", &name))?;
    let path = text.lines().find_map(|l| l.strip_prefix("Path=")).ok_or_else(|| crate::fs::say("It is not known where “{name}” was", &name))?;
    let mut orig = PathBuf::from(fs::percent_decode(path));
    if let Some(top) = &can.top {
        orig = top.join(orig);
    }
    if !orig.is_absolute() || orig.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(crate::fs::say("It is not known where “{name}” was", &name));
    }
    let parent = orig.parent().ok_or_else(|| crate::fs::say("It is not known where “{name}” was", &name))?;
    std::fs::create_dir_all(parent).map_err(|e| copy::about(parent, e))?;
    let dst = ops::unique_dest(parent, orig.file_name().and_then(|n| n.to_str()).unwrap_or(&name));
    copy::move_any(&can.files().join(&name), &dst)?;
    let _ = std::fs::remove_file(&info);
    Ok(dst.display().to_string())
}

/// Put back things from any trash: `(where it was in the trash, where it is now)`, and the first error.
pub fn restore(items: &[String]) -> (Vec<(String, String)>, Option<String>) {
    let cans = all();
    let mut done = vec![];
    for item in items {
        match restore_one(item, &cans) {
            Ok(path) => done.push((item.clone(), path)),
            Err(e) => return (done, Some(e)),
        }
    }
    (done, None)
}

/// Empty every trash. What could not be removed keeps its info and is reported.
pub fn empty() -> Result<(), String> {
    let mut first = None;
    for can in all() {
        for file in copy::children(&can.files()).unwrap_or_default() {
            match copy::remove_any(&file) {
                Ok(()) => forget(&file),
                Err(e) => first = first.or(Some(e)),
            }
        }
        // info files whose file is long gone
        for info in copy::children(&can.root.join("info")).unwrap_or_default() {
            if info.file_stem().is_some_and(|n| !copy::exists(&can.files().join(n))) {
                let _ = std::fs::remove_file(&info);
            }
        }
    }
    first.map_or(Ok(()), Err)
}

/// Drop the info file of something deleted for good straight from a trash.
pub fn forget(file: &Path) {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str())) else { return };
    let Some(root) = dir.parent() else { return };
    let own = root == fs::trash_root() || root.ends_with(format!(".Trash-{}", uid())) || root.ends_with(format!(".Trash/{}", uid()));
    if own && dir.ends_with("files") {
        let _ = std::fs::remove_file(root.join("info").join(format!("{name}.trashinfo")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_belongs_to_the_nearest_mount() {
        let m = parse_mounts(
            "22 1 0:20 / / rw shared:1 - btrfs /dev/a rw\n40 22 8:1 / /run/media/me/My\\040Stick rw - vfat /dev/b rw\n41 22 0:40 / /tmp rw - tmpfs tmpfs rw\n",
        );
        assert_eq!(mount_of(Path::new("/run/media/me/My Stick/a/b"), &m).unwrap(), (PathBuf::from("/run/media/me/My Stick"), "vfat".into()));
        assert_eq!(mount_of(Path::new("/run/media/me/My Stick 2"), &m).unwrap().0, PathBuf::from("/"));
        assert!(is_disk("vfat") && !is_disk("tmpfs") && !is_disk("nfs4") && !is_disk("fuse.sshfs"));
    }

    #[test]
    fn a_disk_trash_keeps_relative_paths_and_free_names() {
        let top = std::env::temp_dir().join(format!("kvarts-filed-can-{}", std::process::id())).canonicalize_or_new();
        let can = Can { root: top.join(format!(".Trash-{}", uid())), top: Some(top.clone()) };
        can.create().unwrap();
        std::fs::write(top.join("a b.txt"), "x").unwrap();
        let (file, info) = reserve(&can, "a b.txt", &top.join("a b.txt")).unwrap();
        assert!(std::fs::read_to_string(&info).unwrap().contains("\nPath=a%20b.txt\n"));
        copy::rename_new(&top.join("a b.txt"), &file).unwrap();
        let (second, _) = reserve(&can, "a b.txt", &top.join("a b.txt")).unwrap();
        assert_eq!(second.file_name().unwrap(), "a b (1).txt");

        let cans = [can];
        // the old place is taken by now: the restored file steps aside
        std::fs::write(top.join("a b.txt"), "newer").unwrap();
        let back = restore_one(&file.display().to_string(), &cans).unwrap();
        assert_eq!(back, top.join("a b (1).txt").display().to_string());
        assert_eq!(std::fs::read_to_string(top.join("a b.txt")).unwrap(), "newer");
        assert!(!info.exists());
        assert!(restore_one("/etc/passwd", &cans).is_err());
        let _ = std::fs::remove_dir_all(&top);
    }

    /// Needs a disk: `KVARTS_TEST_DISK=<mount point> XDG_DATA_HOME=<empty folder> cargo test … -- --ignored`
    #[test]
    #[ignore]
    fn a_disk_keeps_its_own_trash() {
        let top = PathBuf::from(std::env::var("KVARTS_TEST_DISK").unwrap()).canonicalize().unwrap();
        assert!(fs::trash_root().starts_with(std::env::temp_dir()), "not in the real Trash");
        std::fs::write(top.join("ж 1.txt"), "x").unwrap();
        let (moved, error) = trash(&[top.join("ж 1.txt").display().to_string()]);
        assert_eq!(error, None);
        let there = &moved[0].1;
        assert!(Path::new(there).starts_with(top.join(format!(".Trash-{}", uid()))), "{there}");
        assert!(other_files_dirs().contains(&Path::new(there).parent().unwrap().to_path_buf()));
        let (back, error) = restore(std::slice::from_ref(there));
        assert_eq!(error, None);
        assert_eq!(back[0].1, moved[0].0);
        assert_eq!(std::fs::read_to_string(top.join("ж 1.txt")).unwrap(), "x");
    }

    trait New {
        fn canonicalize_or_new(self) -> PathBuf;
    }
    impl New for PathBuf {
        fn canonicalize_or_new(self) -> PathBuf {
            std::fs::create_dir_all(&self).unwrap();
            self.canonicalize().unwrap()
        }
    }
}
