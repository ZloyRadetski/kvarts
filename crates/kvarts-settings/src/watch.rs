//! Keeps the open page's galleries current: waits (inotify) on the folders they are read from and
//! reports which kinds of package changed. Nothing runs while nothing changes; thumbnails of new
//! wallpapers are made here, so the window does not wait for them.
use kvarts_config::packages;
use std::{
    collections::{BTreeSet, HashMap},
    ffi::{CString, OsString},
    io::{Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{ffi::OsStrExt, net::UnixStream},
    },
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// wait for this much silence, so that copying many files is one update…
const QUIET: Duration = Duration::from_millis(300);
/// …but not for longer than this while the events keep coming
const AT_MOST: Duration = Duration::from_secs(3);

pub struct Changed {
    pub kinds: BTreeSet<String>,
    /// what was created, written, renamed or deleted
    pub paths: Vec<PathBuf>,
}

pub struct Watch {
    want: Arc<Mutex<BTreeSet<String>>>,
    wake: Option<UnixStream>,
    pub changed: mpsc::Receiver<Changed>,
}

impl Watch {
    pub fn start() -> Watch {
        let want: Arc<Mutex<BTreeSet<String>>> = Default::default();
        let (tx, changed) = mpsc::channel();
        let wake = UnixStream::pair().ok().and_then(|(ours, theirs)| {
            ours.set_nonblocking(true).ok()?;
            theirs.set_nonblocking(true).ok()?;
            let want = want.clone();
            std::thread::spawn(move || run(theirs, &want, &tx));
            Some(ours)
        });
        Watch { want, wake, changed }
    }

    /// the kinds of package now on screen
    pub fn set(&self, kinds: BTreeSet<String>) {
        let mut want = self.want.lock().unwrap();
        if *want != kinds {
            *want = kinds;
            if let Some(mut w) = self.wake.as_ref() {
                let _ = w.write_all(&[0]);
            }
        }
    }
}

/// what a watched folder stands for: a gallery kind, and for the parent of a folder that does not
/// exist yet, the one name in it that matters
type Watched = HashMap<i32, (PathBuf, Vec<(String, Option<OsString>)>)>;

struct Inotify {
    fd: OwnedFd,
    watched: Watched,
}

impl Inotify {
    fn new(kinds: &BTreeSet<String>) -> Option<Inotify> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return None;
        }
        let mut i = Inotify { fd: unsafe { OwnedFd::from_raw_fd(fd) }, watched: HashMap::new() };
        for kind in kinds {
            for (dir, depth) in packages::watch_dirs(kind) {
                if dir.is_dir() {
                    i.tree(&dir, depth, kind);
                } else if let Some((parent, next)) = missing(&dir) {
                    i.add(&parent, kind, Some(next));
                }
            }
        }
        Some(i)
    }

    fn add(&mut self, dir: &Path, kind: &str, only: Option<OsString>) {
        let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CREATE | libc::IN_DELETE;
        let Ok(c) = CString::new(dir.as_os_str().as_bytes()) else { return };
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask) };
        if wd >= 0 {
            self.watched.entry(wd).or_insert_with(|| (dir.to_path_buf(), vec![])).1.push((kind.to_string(), only));
        }
    }

    fn tree(&mut self, dir: &Path, depth: usize, kind: &str) {
        self.add(dir, kind, None);
        if depth == 0 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for p in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            self.tree(&p, depth - 1, kind);
        }
    }

    fn read(&self, out: &mut Changed) {
        const HEAD: usize = std::mem::size_of::<libc::inotify_event>();
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return;
            }
            let mut at = 0;
            while at + HEAD <= n as usize {
                let ev = unsafe { std::ptr::read_unaligned(buf[at..].as_ptr().cast::<libc::inotify_event>()) };
                let name = &buf[at + HEAD..at + HEAD + ev.len as usize];
                let name = std::ffi::OsStr::from_bytes(name.split(|b| *b == 0).next().unwrap_or_default());
                at += HEAD + ev.len as usize;
                let Some((dir, what)) = self.watched.get(&ev.wd) else { continue };
                for (kind, only) in what {
                    if only.as_deref().is_none_or(|o| o == name) {
                        out.kinds.insert(kind.clone());
                        out.paths.push(dir.join(name));
                    }
                }
            }
        }
    }
}

/// the nearest existing folder above `dir`, and the name in it that would lead to `dir`
fn missing(dir: &Path) -> Option<(PathBuf, OsString)> {
    let child = dir.ancestors().find(|p| p.parent().is_some_and(Path::is_dir))?;
    Some((child.parent()?.to_path_buf(), child.file_name()?.to_os_string()))
}

fn run(mut wake: UnixStream, want: &Mutex<BTreeSet<String>>, tx: &mpsc::Sender<Changed>) {
    let empty = || Changed { kinds: BTreeSet::new(), paths: vec![] };
    let mut kinds = BTreeSet::new();
    let mut inotify: Option<Inotify> = None;
    let mut pending = empty();
    let mut since = Instant::now();
    loop {
        let mut fds = [
            libc::pollfd { fd: wake.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            // a negative fd is skipped
            libc::pollfd { fd: inotify.as_ref().map_or(-1, |i| i.fd.as_raw_fd()), events: libc::POLLIN, revents: 0 },
        ];
        let wait = if pending.kinds.is_empty() { -1 } else { QUIET.as_millis() as i32 };
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 2, wait) };
        if fds[0].revents != 0 {
            let mut b = [0u8; 64];
            // 0 = the window is gone
            if matches!(wake.read(&mut b), Ok(0)) {
                return;
            }
            kinds = want.lock().unwrap().clone();
            inotify = Inotify::new(&kinds);
            pending = empty();
            continue;
        }
        if fds[1].revents != 0 {
            let first = pending.kinds.is_empty();
            if let Some(i) = &inotify {
                i.read(&mut pending);
            }
            if first {
                since = Instant::now();
            }
        }
        if !pending.kinds.is_empty() && (n == 0 || since.elapsed() >= AT_MOST) {
            // watch the folders that appeared before reading them: nothing slips in between
            inotify = Inotify::new(&kinds);
            if pending.kinds.contains("wallpapers") {
                packages::cards("wallpapers"); // makes the missing thumbnails
            }
            if tx.send(std::mem::replace(&mut pending, empty())).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_and_a_folder_that_appears_later_are_reported() {
        let d = std::env::temp_dir().join(format!("kvarts-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // the only test of this crate that sets XDG_*
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &d);
            std::env::set_var("XDG_DATA_DIRS", d.join("none"));
        }
        let w = Watch::start();
        w.set(["wallpapers".to_string()].into());
        std::thread::sleep(Duration::from_millis(200));
        // ~/.local/share/wallpapers does not exist yet
        let walls = d.join("wallpapers");
        std::fs::create_dir(&walls).unwrap();
        let next = || w.changed.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(next().kinds.contains("wallpapers"));
        std::fs::write(walls.join("a.png"), b"x").unwrap();
        assert!(next().paths.contains(&walls.join("a.png")));
        std::fs::remove_file(walls.join("a.png")).unwrap();
        assert!(next().paths.contains(&walls.join("a.png")));
        std::fs::write(d.join("unrelated"), b"x").unwrap();
        assert!(w.changed.recv_timeout(Duration::from_secs(1)).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
