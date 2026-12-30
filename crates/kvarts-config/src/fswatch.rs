//! Tells when something changes in folders or files (inotify): nothing runs until then.
//! What to watch for application icons is in `icons::watched` and `icons::watched_entries`.
use std::{
    collections::HashSet,
    ffi::CString,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// an install or an upgrade writes many files: it is one change, told when nothing came for so long
const SETTLE: Duration = Duration::from_millis(300);
/// a folder that never comes to rest is told about anyway
const PATIENCE: Duration = Duration::from_secs(5);

const IN_FOLDER: u32 = libc::IN_CREATE | libc::IN_CLOSE_WRITE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_DELETE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
/// a file replaced by a rename loses a name (IN_ATTRIB), not always the inode
const IN_FILE: u32 = libc::IN_CLOSE_WRITE | libc::IN_ATTRIB | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Paths {
    /// what is directly inside is watched; one that does not exist yet is waited for
    pub dirs: Vec<PathBuf>,
    /// single files, for those in a folder where too much else happens; one that does not exist yet is waited for
    pub files: Vec<PathBuf>,
}

struct Watch {
    fd: OwnedFd,
    /// the watches that count; the others only wait for a missing folder or file
    real: HashSet<i32>,
    missing: Vec<PathBuf>,
}

impl Watch {
    fn new(paths: &Paths) -> std::io::Result<Watch> {
        let raw = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if raw < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut w = Watch { fd: unsafe { OwnedFd::from_raw_fd(raw) }, real: HashSet::new(), missing: vec![] };
        w.missing = paths.dirs.iter().filter(|d| !d.is_dir()).chain(paths.files.iter().filter(|f| !f.exists())).cloned().collect();
        // before the real ones: a second watch of one folder replaces the events of the first
        for d in &w.missing {
            if let Some(up) = d.ancestors().skip(1).find(|p| p.is_dir()) {
                w.add(up, libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_ONLYDIR);
            }
        }
        for (list, mask) in [(&paths.dirs, IN_FOLDER | libc::IN_ONLYDIR), (&paths.files, IN_FILE)] {
            for p in list {
                let wd = w.add(p, mask);
                w.real.extend(wd);
            }
        }
        Ok(w)
    }

    fn add(&self, path: &Path, mask: u32) -> Option<i32> {
        let c = CString::new(path.as_os_str().as_bytes()).ok()?;
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask) };
        (wd >= 0).then_some(wd)
    }

    /// waits for an event; false when none came in `ms` (-1: waits for ever)
    fn poll(&self, ms: i32) -> bool {
        let mut p = libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut p, 1, ms) > 0 }
    }

    /// reads what came; true when it is about something watched
    fn drain(&self) -> bool {
        const HEAD: usize = std::mem::size_of::<libc::inotify_event>();
        let mut buf = [0u8; 8192];
        let mut real = false;
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut rest = &buf[..n as usize];
            while rest.len() >= HEAD {
                let e: libc::inotify_event = unsafe { std::ptr::read_unaligned(rest.as_ptr().cast()) };
                real |= self.real.contains(&e.wd) || e.mask & libc::IN_Q_OVERFLOW != 0;
                rest = rest.get(HEAD + e.len as usize..).unwrap_or(&[]);
            }
        }
        real || self.missing.iter().any(|p| p.exists())
    }
}

/// Calls `changed` after every change, on a thread of its own. `paths` is asked again each time: what to watch may
/// have changed too. When this returns, the watches are set: what is read from then on cannot miss a change.
pub fn watch(who: &'static str, paths: impl Fn() -> Paths + Send + 'static, changed: impl Fn() + Send + 'static) {
    let mut w = match Watch::new(&paths()) {
        Ok(w) => w,
        Err(e) => return eprintln!("{who}: changes on disk will not be noticed: inotify: {e}"),
    };
    std::thread::spawn(move || {
        loop {
            w.poll(-1);
            let begin = Instant::now();
            let mut real = w.drain();
            while begin.elapsed() < PATIENCE && w.poll(SETTLE.as_millis() as i32) {
                real |= w.drain();
            }
            // new watches in any case: a folder on the way to a missing one may be there now, and the next is made inside it.
            // Before `changed`, so a change made while it reads the disk is told again
            match Watch::new(&paths()) {
                Ok(n) => {
                    real |= w.drain();   // what came, or came into being, while the new ones were set
                    w = n;
                }
                Err(e) => eprintln!("{who}: inotify: {e}"),
            }
            if real {
                changed();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc};

    #[test]
    fn every_way_to_change_a_file_is_noticed_once() {
        let d = std::env::temp_dir().join(format!("kvarts-fswatch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (dir, late, busy) = (d.join("dir"), d.join("up/late"), d.join("busy"));
        for p in [&dir, &busy] {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(dir.join("a"), "1").unwrap();
        fs::write(busy.join("one"), "1").unwrap();
        let p = Paths { dirs: vec![dir.clone(), late.clone()], files: vec![busy.join("one"), busy.join("later")] };
        let (tx, rx) = mpsc::channel();
        watch("test", move || p.clone(), move || { let _ = tx.send(()); });
        std::thread::sleep(Duration::from_millis(200));
        let told = |what: &str| {
            rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("not noticed: {what}"));
            assert!(rx.recv_timeout(SETTLE * 2).is_err(), "told twice: {what}");
        };
        fs::write(dir.join("a"), "2").unwrap();
        fs::write(dir.join("b"), "2").unwrap();
        told("written in place, and a new file");
        fs::write(d.join("x"), "3").unwrap();
        fs::rename(d.join("x"), dir.join("a")).unwrap();
        told("replaced by a rename");
        fs::remove_file(dir.join("b")).unwrap();
        told("removed");
        for n in ["2", "3"] {
            fs::write(d.join("x"), n).unwrap();
            fs::rename(d.join("x"), busy.join("one")).unwrap();
            told("a single file replaced");
        }
        fs::write(busy.join("other"), "1").unwrap();
        fs::write(d.join("y"), "1").unwrap();
        assert!(rx.recv_timeout(SETTLE * 3).is_err(), "nothing watched has changed");
        fs::write(busy.join("later"), "1").unwrap();
        told("a single file that was missing");
        fs::write(busy.join("later"), "2").unwrap();
        told("the same file, written again");
        fs::remove_file(busy.join("later")).unwrap();
        told("a single file removed");
        fs::write(d.join("x"), "1").unwrap();
        fs::rename(d.join("x"), busy.join("later")).unwrap();
        told("a single file back, by a rename");
        // one step at a time: the folder above it is there long before it
        fs::create_dir(late.parent().unwrap()).unwrap();
        assert!(rx.recv_timeout(SETTLE * 3).is_err(), "only the folder above is there");
        fs::create_dir(&late).unwrap();
        told("a folder that was missing");
        fs::write(late.join("c"), "1").unwrap();
        told("a file in it");
        fs::remove_dir_all(d).unwrap();
    }
}
