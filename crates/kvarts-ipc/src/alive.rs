//! "I am alive" for systemd. A daemon that serves a socket ([`crate::serve`]) gets it without asking: systemd
//! restarts a daemon that crashes by itself, but one that hangs, or whose state a panic has poisoned, still
//! looks like a running process.
//!
//! - every [`BEAT`] the snapshot of each socket is taken (so its locks are free and its state is whole) and
//!   systemd is told; without that for [`LIMIT`] it kills the daemon and starts it again;
//! - after a panic the same checks run at once, and a daemon with a poisoned state exits to be restarted. A panic
//!   that harmed only its own job (one picture, one file) takes nothing else down;
//! - a task the daemon is useless without is started by [`essential`].
//!
//! The daemon asks for the watchdog itself once it serves, so a slow start is never taken for a hang. The unit
//! needs only `NotifyAccess=main`. Without systemd (`kvarts-dev`, tests) nothing here acts.
use std::{
    cell::Cell,
    os::unix::{ffi::OsStrExt, net::UnixDatagram},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Arc, Mutex, Once},
    time::Duration,
};
use tokio::sync::Notify;

const BEAT: Duration = Duration::from_secs(15);
/// long enough for a computer that is swapping or building: a daemon killed for nothing is worse than a late rescue
const LIMIT: Duration = Duration::from_secs(60);

type Check = Arc<dyn Fn() + Send + Sync>;
static CHECKS: Mutex<Vec<Check>> = Mutex::new(Vec::new());
static PANICKED: Notify = Notify::const_new();

thread_local!(static PROBING: Cell<bool> = const { Cell::new(false) });

/// Is this snapshot taken only to see that the daemon is well? Then nobody new is listening, and a snapshot that
/// also refreshes something can leave that out.
pub fn probing() -> bool {
    PROBING.get()
}

/// Start a task that must run as long as the daemon does: when it ends or panics, the daemon exits and systemd
/// starts it again, instead of going on without one of its functions.
pub fn essential<F>(name: &'static str, task: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let task = tokio::spawn(task);
    tokio::spawn(async move {
        let end = task.await;
        // cancelled: the runtime itself is going away
        if end.as_ref().is_err_and(|e| e.is_cancelled()) || !supervised() {
            return;
        }
        eprintln!("the task \"{name}\" ended, restarting the daemon");
        std::process::exit(1);
    });
}

fn supervised() -> bool {
    std::env::var_os("NOTIFY_SOCKET").is_some()
}

/// watch over one more served socket; `check` takes its snapshot
pub(crate) fn watch(check: Check) {
    if !supervised() {
        return;
    }
    CHECKS.lock().unwrap().push(check);
    static START: Once = Once::new();
    START.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            before(info);
            PANICKED.notify_one();
        }));
        tokio::spawn(async {
            tell(&format!("WATCHDOG_USEC={}", LIMIT.as_micros()));
            loop {
                if !well(&CHECKS.lock().unwrap().clone()) {
                    eprintln!("a panic left the daemon's state broken, restarting it");
                    std::process::exit(1);
                }
                tell("WATCHDOG=1");
                tokio::select! {
                    _ = tokio::time::sleep(BEAT) => {}
                    // the hook runs before the panicking thread lets go of its locks, and that is what poisons them
                    _ = PANICKED.notified() => tokio::time::sleep(Duration::from_millis(200)).await,
                }
            }
        });
    });
}

/// false when a check panics (a poisoned lock); a check that never returns ends the beat, and systemd acts
fn well(checks: &[Check]) -> bool {
    PROBING.set(true);
    let ok = checks.iter().all(|c| catch_unwind(AssertUnwindSafe(|| c())).is_ok());
    PROBING.set(false);
    ok
}

fn tell(what: &str) {
    if let Some(to) = std::env::var_os("NOTIFY_SOCKET") {
        if let Err(e) = send(to.as_bytes(), what) {
            eprintln!("systemd was not told {what}: {e}");
        }
    }
}

/// one datagram to systemd's socket; a name that starts with `@` is an abstract one
fn send(to: &[u8], what: &str) -> std::io::Result<()> {
    use std::os::{linux::net::SocketAddrExt, unix::net::SocketAddr};
    let addr = match to.strip_prefix(b"@") {
        Some(name) => SocketAddr::from_abstract_name(name)?,
        None => SocketAddr::from_pathname(std::ffi::OsStr::from_bytes(to))?,
    };
    let s = UnixDatagram::unbound()?;
    // a full queue must not hang the very task that shows the daemon does not hang
    s.set_nonblocking(true)?;
    s.send_to_addr(what.as_bytes(), &addr).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poisoned_state_is_not_well() {
        let state = Arc::new(Mutex::new(0));
        let s = state.clone();
        let check: Check = Arc::new(move || drop(s.lock().unwrap()));
        assert!(well(&[check.clone()]));
        let s = state.clone();
        let _ = std::thread::spawn(move || {
            let _held = s.lock().unwrap();
            panic!("on purpose");
        })
        .join();
        assert!(!well(&[check]));
        assert!(!probing());
    }

    #[test]
    fn a_check_knows_that_it_is_one() {
        let seen = Arc::new(Mutex::new(false));
        let s = seen.clone();
        assert!(well(&[Arc::new(move || *s.lock().unwrap() = probing())]));
        assert!(*seen.lock().unwrap());
        assert!(!probing());
    }

    #[test]
    fn systemd_gets_the_message() {
        let path = std::env::temp_dir().join(format!("kvarts-alive-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let systemd = UnixDatagram::bind(&path).unwrap();
        send(path.as_os_str().as_bytes(), "WATCHDOG=1").unwrap();
        let mut buf = [0; 32];
        let n = systemd.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"WATCHDOG=1");
        std::fs::remove_file(&path).unwrap();
    }
}
