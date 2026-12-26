//! The one way `kvarts-filed` puts files somewhere. Jobs, undo, Trash and archives all go through here, so the rules
//! hold everywhere: a name is never taken over by accident, a half-written file never stands under its real name,
//! and a source is removed only once its copy is on the disk.
use std::{
    ffi::CString,
    fs::{File, Metadata},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            ffi::OsStrExt,
            fs::{symlink, DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
        },
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Called with the bytes just written; answers `true` to stop.
pub type Tick<'a> = dyn FnMut(u64) -> bool + 'a;

fn cstr(p: &Path) -> io::Result<CString> {
    CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))
}

fn check(ret: libc::c_int) -> io::Result<()> {
    if ret == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// An error with the name of the file it is about.
pub fn about(path: &Path, e: std::io::Error) -> String {
    format!("{}: {}", path.file_name().unwrap_or(path.as_os_str()).to_string_lossy(), crate::fs::why(&e))
}

pub fn exists(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// A hidden name in `dir` for something not finished yet.
pub fn temp_in(dir: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let p = dir.join(format!(".kvarts-part-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if !exists(&p) {
            return p;
        }
    }
}

/// Rename that fails with `AlreadyExists` instead of replacing what is there.
pub fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    let (s, d) = (cstr(src)?, cstr(dst)?);
    let r = check(unsafe { libc::renameat2(libc::AT_FDCWD, s.as_ptr(), libc::AT_FDCWD, d.as_ptr(), libc::RENAME_NOREPLACE) });
    match r {
        // some filesystems (FUSE, older drivers) do not know the flag
        Err(e) if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)) => {
            if exists(dst) {
                return Err(io::Error::from_raw_os_error(libc::EEXIST));
            }
            std::fs::rename(src, dst)
        }
        r => r,
    }
}

/// Things may be added to and removed from this folder.
pub fn writable(dir: &Path) -> io::Result<()> {
    check(unsafe { libc::access(cstr(dir)?.as_ptr(), libc::W_OK | libc::X_OK) })
}

/// The rename cannot work between these two places, so the data has to be copied.
pub fn needs_copy(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(libc::EXDEV | libc::ENOSYS | libc::EOPNOTSUPP))
}

/// Give `dst` the permissions and dates of the original. FAT and network drives refuse some of it; the data is
/// what matters there.
pub fn apply_meta(dst: &Path, meta: &Metadata) {
    if !meta.file_type().is_symlink() {
        let _ = std::fs::set_permissions(dst, meta.permissions());
    }
    if let Ok(c) = cstr(dst) {
        let times = [
            libc::timespec { tv_sec: meta.atime(), tv_nsec: meta.atime_nsec() },
            libc::timespec { tv_sec: meta.mtime(), tv_nsec: meta.mtime_nsec() },
        ];
        unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
    }
}

fn write_data(src: &Path, meta: &Metadata, dst: &Path, tick: &mut Tick) -> io::Result<bool> {
    let mut from = File::open(src)?;
    // private until the real permissions are set at the end
    let mut to = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dst)?;
    // btrfs and XFS share the blocks: instant, and takes no space
    if unsafe { libc::ioctl(to.as_raw_fd(), libc::FICLONE as _, from.as_raw_fd()) } == 0 {
        return Ok(!tick(meta.len()));
    }
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if n == 0 {
            return Ok(true);
        }
        to.write_all(&buf[..n])?;
        if tick(n as u64) {
            return Ok(false);
        }
    }
}

fn write_leaf(src: &Path, meta: &Metadata, dst: &Path, tick: &mut Tick) -> io::Result<bool> {
    let ft = meta.file_type();
    let whole = if ft.is_symlink() {
        symlink(std::fs::read_link(src)?, dst)?;
        true
    } else if ft.is_file() {
        write_data(src, meta, dst, tick)?
    } else if ft.is_fifo() || ft.is_socket() {
        // opening a pipe would wait for a writer forever: make a new one instead
        check(unsafe { libc::mknod(cstr(dst)?.as_ptr(), meta.mode(), 0) })?;
        true
    } else {
        return Err(io::Error::from_raw_os_error(libc::EOPNOTSUPP));
    };
    if whole {
        if ft.is_file() {
            crate::marks::copy_tags(src, dst);
        }
        apply_meta(dst, meta);
    }
    Ok(whole)
}

/// Phones and other GVfs mounts often cannot rename, so nothing can be prepared aside there.
fn cannot_rename(dst: &Path) -> bool {
    std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|rt| !rt.is_empty() && dst.starts_with(Path::new(&rt).join("gvfs")))
}

/// Copy anything but a folder. The old file, if `replace`, stays until the new one is complete.
/// `Ok(false)`: stopped by `tick`, nothing left behind.
pub fn copy_leaf(src: &Path, meta: &Metadata, dst: &Path, replace: bool, tick: &mut Tick) -> Result<bool, String> {
    let direct = cannot_rename(dst);
    let tmp = if direct { dst.to_path_buf() } else { temp_in(dst.parent().unwrap_or(Path::new("/"))) };
    if direct && replace {
        std::fs::remove_file(dst).map_err(|e| about(dst, e))?;
    }
    if direct && exists(dst) {
        return Err(taken(dst));
    }
    let res = write_leaf(src, meta, &tmp, tick).and_then(|whole| {
        if whole && !direct {
            if replace { std::fs::rename(&tmp, dst)? } else { rename_new(&tmp, dst)? }
        }
        Ok(whole)
    });
    if !matches!(res, Ok(true)) {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(|e| about(src, e))
}

/// Every entry of a folder, or an error: an unreadable one must not be silently left out of a copy.
pub fn children(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let list = std::fs::read_dir(dir).and_then(|rd| rd.map(|e| e.map(|e| e.path())).collect::<io::Result<Vec<_>>>());
    list.map_err(|e| about(dir, e))
}

/// Copy a file or a whole folder to a name that is free. On an error nothing is left at `dst`.
pub fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = src.symlink_metadata().map_err(|e| about(src, e))?;
    if !meta.is_dir() {
        return copy_leaf(src, &meta, dst, false, &mut |_| false).map(|_| ());
    }
    // listed first, so a copy made inside its own source does not find itself
    let list = children(src)?;
    std::fs::DirBuilder::new().mode(0o700).create(dst).map_err(|e| about(dst, e))?;
    for c in list {
        if let Err(e) = copy_tree(&c, &dst.join(c.file_name().unwrap_or_default())) {
            let _ = std::fs::remove_dir_all(dst);
            return Err(e);
        }
    }
    apply_meta(dst, &meta);
    Ok(())
}

pub fn remove_any(path: &Path) -> Result<(), String> {
    let meta = path.symlink_metadata().map_err(|e| about(path, e))?;
    if meta.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }.map_err(|e| about(path, e))
}

/// Wait until everything copied to the filesystem of `dir` is really on the disk.
pub fn sync_fs(dir: &Path) -> Result<(), String> {
    let f = File::open(dir).map_err(|e| about(dir, e))?;
    check(unsafe { libc::syncfs(f.as_raw_fd()) }).map_err(|e| about(dir, e))
}

/// Move to a free name, copying when it is another disk.
pub fn move_any(src: &Path, dst: &Path) -> Result<(), String> {
    match rename_new(src, dst) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(taken(dst)),
        Err(e) if !needs_copy(&e) => return Err(about(src, e)),
        Err(_) => {}
    }
    // do not copy gigabytes only to find that the original cannot be removed
    writable(src.parent().unwrap_or(Path::new("/"))).map_err(|e| about(src, e))?;
    copy_tree(src, dst)?;
    sync_fs(dst.parent().unwrap_or(Path::new("/")))?;
    let is_dir = src.symlink_metadata().is_ok_and(|m| m.is_dir());
    remove_any(src).inspect_err(|_| {
        // a folder may be half gone by now, then the copy is the only whole one
        if !is_dir {
            let _ = std::fs::remove_file(dst);
        }
    })
}

/// The message for a name that is in use.
pub fn taken(dst: &Path) -> String {
    let name = dst.file_name().unwrap_or_default().to_string_lossy().into_owned();
    kvarts_config::i18n::tr("“{name}” already exists").replace("{name}", &name)
}
