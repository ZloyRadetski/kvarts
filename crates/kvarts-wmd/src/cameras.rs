//! Which programs hold a camera open. Most (browsers, calls, OBS) open `/dev/video*` themselves, past PipeWire,
//! so the only place to see them is the files the processes hold.
//!
//! `/proc` is read when a camera is opened or closed, and every few seconds while one is in use (an open file can be
//! handed to another process, which wakes nobody); with no camera in use this sleeps.
//! Not seen: programs of other users and of root, their files cannot be read.

use kvarts_proto::CameraUse;
use std::{
    ffi::CString,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};

/// programs try every camera for a moment to list them: that is not use
const SETTLE: Duration = Duration::from_millis(400);
const IN_USE_MS: i32 = 3000;

fn is_camera(name: &str) -> bool {
    name.strip_prefix("video").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `…/app-flatpak-org.app.Name-1234.scope` → `org.app.Name`
fn flatpak_id(cgroup: &str) -> Option<&str> {
    let unit = cgroup.trim_end().rsplit('/').find_map(|p| p.strip_prefix("app-flatpak-")?.strip_suffix(".scope"))?;
    Some(unit.rsplit_once('-').map_or(unit, |(id, _)| id))
}

/// the camera server itself: who uses a camera through it is seen in PipeWire. By the full path: a program may call
/// itself anything
fn is_server(exe: &Path) -> bool {
    ["/usr/bin/pipewire", "/usr/bin/wireplumber"].iter().any(|s| exe == Path::new(s))
}

fn device_name(node: &str) -> String {
    std::fs::read_to_string(format!("/sys/class/video4linux/{node}/name")).map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| node.to_string())
}

fn scan(dev: &Path) -> Vec<CameraUse> {
    let mut out = vec![];
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !p.file_name().as_bytes().first().is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let proc = p.path();
        // another user's process: not readable
        let Ok(fds) = std::fs::read_dir(proc.join("fd")) else { continue };
        for fd in fds.flatten() {
            let Ok(to) = std::fs::read_link(fd.path()) else { continue };
            let Some(node) = to.file_name().and_then(|n| n.to_str()).filter(|n| is_camera(n) && to.parent() == Some(dev)) else { continue };
            let exe = std::fs::read_link(proc.join("exe")).unwrap_or_default();
            if is_server(&exe) {
                break;
            }
            let cgroup = std::fs::read_to_string(proc.join("cgroup")).unwrap_or_default();
            // an updated program that still runs: "…/firefox (deleted)"
            let file = exe.file_name().map(|n| n.to_string_lossy().trim_end_matches(" (deleted)").to_string()).unwrap_or_default();
            out.push(CameraUse { app: flatpak_id(&cgroup).map_or(file, str::to_string), device: device_name(node) });
        }
    }
    out.sort();
    out.dedup();
    out
}

fn add_watch(fd: i32, path: &Path, mask: u32) {
    if let Ok(c) = CString::new(path.as_os_str().as_bytes()) {
        // adding a watched path again only refreshes it
        unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask) };
    }
}

/// tells `changed` the list at every change of it; `dev`: the folder of the devices
pub fn watch(dev: PathBuf, changed: impl Fn(Vec<CameraUse>) + Send + 'static) {
    std::thread::spawn(move || {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            eprintln!("kvarts-wmd: cameras: inotify: {}", std::io::Error::last_os_error());
            return;
        }
        let mut buf = [0u8; 4096];
        let mut last = vec![];
        loop {
            // a camera can be plugged in, and may be opened by us only after its access list is set
            add_watch(fd, &dev, libc::IN_CREATE | libc::IN_ATTRIB);
            for e in std::fs::read_dir(&dev).into_iter().flatten().flatten() {
                if e.file_name().to_str().is_some_and(is_camera) {
                    add_watch(fd, &e.path(), libc::IN_OPEN | libc::IN_CLOSE);
                }
            }
            let now = scan(&dev);
            if now != last {
                last = now;
                changed(last.clone());
            }
            let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            unsafe { libc::poll(&mut p, 1, if last.is_empty() { -1 } else { IN_USE_MS }) };
            if p.revents != 0 {
                std::thread::sleep(SETTLE);
                while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn names() {
        assert!(is_camera("video0") && is_camera("video12"));
        assert!(!is_camera("video") && !is_camera("videofoo") && !is_camera("v4l"));
        assert_eq!(flatpak_id("0::/user.slice/app.slice/app-flatpak-com.obsproject.Studio-4242.scope\n"), Some("com.obsproject.Studio"));
        assert_eq!(flatpak_id("0::/user.slice/app.slice/app-firefox-1.scope\n"), None);
        assert!(is_server(Path::new("/usr/bin/pipewire")) && !is_server(Path::new("/home/me/pipewire")));
    }

    #[test]
    fn a_camera_is_listed_while_it_is_open() {
        let dev = std::env::temp_dir().join(format!("kvarts-cam-{}", std::process::id()));
        std::fs::create_dir_all(&dev).unwrap();
        let dev = dev.canonicalize().unwrap();
        let (tx, rx) = mpsc::channel();
        watch(dev.clone(), move |l| drop(tx.send(l)));
        std::thread::sleep(Duration::from_millis(200));
        // plugged in while we watch
        std::fs::write(dev.join("video0"), "").unwrap();
        std::thread::sleep(SETTLE * 2);
        let wait = Duration::from_secs(5);
        drop(std::fs::File::open(dev.join("video0")).unwrap());
        assert!(rx.recv_timeout(SETTLE * 3).is_err(), "a moment is not use");
        let cam = std::fs::File::open(dev.join("video0")).unwrap();
        let l = rx.recv_timeout(wait).unwrap();
        assert_eq!((l.len(), l[0].device.as_str()), (1, "video0"));
        drop(cam);
        assert_eq!(rx.recv_timeout(wait).unwrap(), []);
        std::fs::remove_dir_all(dev).unwrap();
    }
}
