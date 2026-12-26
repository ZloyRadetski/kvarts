//! Shared plumbing: a daemon publishes events (JSON lines) and receives commands on
//! `<runtime_dir>/<name>.sock`. A new client first gets a snapshot, then live events.
pub mod alive;
pub mod grants;
pub mod undo;

use anyhow::Result;
use serde::{de::DeserializeOwned, Serialize};
use std::{path::PathBuf, sync::Arc};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{broadcast, mpsc},
};

/// `$KVARTS_RUNTIME_DIR` (dev sessions) or `$XDG_RUNTIME_DIR/kvarts`. Without a runtime directory (not a
/// login session) the folder is one per user in /tmp, never a shared `/tmp/kvarts` another user could own first.
pub fn runtime_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KVARTS_RUNTIME_DIR") {
        return d.into();
    }
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(d).join("kvarts");
    }
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
    PathBuf::from(format!("/tmp/kvarts-{uid}"))
}

/// Make `dir` ours alone (0700). Refuses a folder somebody else owns: its sockets could be impostors.
fn private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let me = std::fs::metadata("/proc/self")?.uid();
    let m = std::fs::symlink_metadata(dir)?;
    if m.uid() != me || !m.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{} is not our own folder", dir.display())));
    }
    if m.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub type Snapshot<E> = Arc<dyn Fn() -> E + Send + Sync>;
pub type OnCommand<C> = Arc<dyn Fn(C) + Send + Sync>;
/// like [`OnCommand`], also given who sent it, to answer that connection alone
pub type OnCommandFrom<C, E> = Arc<dyn Fn(C, &Client<E>) + Send + Sync>;

/// one connection, as a command handler sees it
pub struct Client<E> {
    /// a number of the connection, which [`OnGone`] later reports as closed
    pub id: u64,
    /// the pid of the connected process (from the socket's peer credentials)
    pub pid: Option<u32>,
    /// the slots of a UI process (`panel`, `panel,polkit`), None for any other process
    pub slot: Option<String>,
    direct: mpsc::UnboundedSender<E>,
}
impl<E> Clone for Client<E> {
    fn clone(&self) -> Self {
        Client { id: self.id, pid: self.pid, slot: self.slot.clone(), direct: self.direct.clone() }
    }
}
impl<E> Client<E> {
    /// an event for this connection only (nothing happens once it has closed)
    pub fn send(&self, e: E) {
        let _ = self.direct.send(e);
    }

    /// a client of no socket and what was sent to it, for the tests of a daemon
    pub fn test(id: u64, slot: Option<&str>) -> (Client<E>, mpsc::UnboundedReceiver<E>) {
        let (direct, rx) = mpsc::unbounded_channel();
        (Client { id, pid: None, slot: slot.map(str::to_string), direct }, rx)
    }
}

/// like [`OnCommand`], also given a number of the connection, which [`OnGone`] later reports as closed
pub type OnCommandClient<C> = Arc<dyn Fn(C, u64) + Send + Sync>;
/// a connection closed, for whatever reason (the client exited or crashed); no command of it follows
pub type OnGone = Arc<dyn Fn(u64) + Send + Sync>;

/// the longest command line a client may send; a client that goes over is dropped
const MAX_LINE: usize = 64 * 1024;

/// the permission a command needs (`None` = free)
pub type Needs<C> = fn(&C) -> Option<&'static str>;
/// an event as a client may see it (`may` = does it hold this permission); `None` = not for it at all
pub type See<E> = fn(E, may: &dyn Fn(&str) -> bool) -> Option<E>;

pub struct Guard<E, C> {
    pub command: Needs<C>,
    pub event: See<E>,
}
impl<E, C> Clone for Guard<E, C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E, C> Copy for Guard<E, C> {}

/// everything for everyone
fn open<E, C>() -> Guard<E, C> {
    Guard { command: |_| None, event: |e, _| Some(e) }
}

pub async fn serve<E, C>(name: &str, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommand<C>) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    serve_guarded(name, events, snapshot, on_cmd, open()).await
}

/// `serve`, limiting the UI processes of the slots to what their packages declared (see [`grants`])
pub async fn serve_guarded<E, C>(name: &str, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommand<C>, guard: Guard<E, C>) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    listen(name, None, events, snapshot, Arc::new(move |c, _| on_cmd(c)), no_gone(), guard).await
}

/// `serve_guarded` for a daemon that keeps state per connection
pub async fn serve_sessions<E, C>(name: &str, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommandClient<C>, on_gone: OnGone, guard: Guard<E, C>) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    listen(name, None, events, snapshot, Arc::new(move |c, from| on_cmd(c, from.id)), on_gone, guard).await
}

fn no_gone() -> OnGone {
    Arc::new(|_| {})
}

/// `serve` for a daemon that answers single connections and checks itself who may say what
pub async fn serve_clients<E, C>(name: &str, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommandFrom<C, E>, on_gone: OnGone) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    listen(name, None, events, snapshot, on_cmd, on_gone, open()).await
}

/// `serve` for the process of one slot and nobody else: for a socket that takes a password
pub async fn serve_only_slot<E, C>(name: &str, slot: &'static str, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommand<C>) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    listen(name, Some(slot), events, snapshot, Arc::new(move |c, _| on_cmd(c)), no_gone(), open()).await
}

/// Errors when another live daemon already answers on this socket. A daemon started on a second session bus (a nested
/// KWin started for a test: its bus activates ours by name) shares the runtime folder, and would take the socket away
/// from the running session without a word. Daemons call it first, before they write or apply anything.
/// The session's own systemd service always gets its socket.
pub fn ensure_free(name: &str) -> Result<()> {
    let own = std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|c| is_service_cgroup(&c));
    ensure_free_at(&runtime_dir().join(format!("{name}.sock")), own)
}

fn ensure_free_at(path: &std::path::Path, own: bool) -> Result<()> {
    // a socket left by a dead daemon refuses the connection
    if !own && std::os::unix::net::UnixStream::connect(path).is_ok() {
        anyhow::bail!("{} belongs to a running daemon, not taking it over", path.display());
    }
    Ok(())
}

/// `…/session.slice/kvarts-filed.service`
fn is_service_cgroup(cgroup: &str) -> bool {
    cgroup.lines().any(|l| l.rsplit('/').next().is_some_and(|u| u.starts_with("kvarts-") && u.ends_with(".service")))
}

async fn listen<E, C>(name: &str, only: Option<&'static str>, events: broadcast::Sender<E>, snapshot: Snapshot<E>, on_cmd: OnCommandFrom<C, E>, on_gone: OnGone, guard: Guard<E, C>) -> Result<()>
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    let dir = runtime_dir();
    private_dir(&dir)?;
    let path = dir.join(format!("{name}.sock"));
    ensure_free(name)?;
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    eprintln!("listening on {}", path.display());
    let probe = snapshot.clone();
    alive::watch(Arc::new(move || drop(probe())));
    loop {
        let (s, _) = listener.accept().await?;
        let pid = s.peer_cred().ok().and_then(|c| c.pid());
        let slot = pid.and_then(grants::slot_of_pid);
        // best effort: the pid must still be the same slot's process after resolving (not recycled meanwhile)
        if pid.and_then(grants::slot_of_pid) != slot {
            eprintln!("refused a client of {name}.sock: its process changed while it was identified");
            continue;
        }
        if only.is_some_and(|want| !is_slot(slot.as_deref(), want)) {
            eprintln!("refused a client of {name}.sock: not the {} slot", only.unwrap_or_default());
            continue;
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        tokio::spawn(client(s, events.subscribe(), snapshot.clone(), on_cmd.clone(), on_gone.clone(), guard, slot, pid.map(|p| p as u32), id));
    }
}

/// a process may hold several slots (`KVARTS_SLOT=panel,polkit`)
fn is_slot(have: Option<&str>, want: &str) -> bool {
    have.is_some_and(|h| h.split(',').any(|s| s == want))
}

fn line<E: Serialize>(e: &E) -> Vec<u8> {
    let mut v = serde_json::to_vec(e).unwrap_or_default();
    v.push(b'\n');
    v
}

#[allow(clippy::too_many_arguments)]
async fn client<E, C>(stream: UnixStream, mut ev: broadcast::Receiver<E>, snap: Snapshot<E>, on_cmd: OnCommandFrom<C, E>, on_gone: OnGone, guard: Guard<E, C>, slot: Option<String>, pid: Option<u32>, id: u64)
where
    E: Serialize + Clone + Send + 'static,
    C: DeserializeOwned + Send + 'static,
{
    let (rd, mut wr) = stream.into_split();
    let who = slot.clone();
    let seen = move |e: E| (guard.event)(e, &|p| grants::may(who.as_deref(), p));
    if let Some(first) = seen(snap()) {
        if wr.write_all(&line(&first)).await.is_err() {
            return;
        }
    }
    let (direct, mut to_me) = mpsc::unbounded_channel::<E>();
    let from = Client { id, pid, slot: slot.clone(), direct };
    let mut reader = tokio::spawn(async move {
        let mut rd = BufReader::new(rd);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            // at most MAX_LINE + 1 bytes per read: a longer line (no newline within the cap) drops the client
            match (&mut rd).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if buf.len() > MAX_LINE {
                eprintln!("dropped a client: command line over {MAX_LINE} bytes");
                break;
            }
            if let Ok(c) = serde_json::from_slice::<C>(&buf) {
                match (guard.command)(&c).filter(|p| !grants::may(slot.as_deref(), p)) {
                    None => on_cmd(c, &from),
                    Some(p) => eprintln!("refused: the package of slot {} did not declare \"{p}\"", slot.as_deref().unwrap_or_default()),
                }
            }
        }
    });
    let mut ended = false;
    loop {
        tokio::select! {
            e = ev.recv() => {
                let e = match e {
                    Ok(e) => e,
                    Err(broadcast::error::RecvError::Lagged(_)) => snap(),
                    Err(_) => break,
                };
                let Some(out) = seen(e).map(|e| line(&e)) else { continue };
                if wr.write_all(&out).await.is_err() { break }
            }
            // an answer for this connection alone (never `None` while the reader keeps its sender)
            Some(e) = to_me.recv() => {
                let Some(out) = seen(e).map(|e| line(&e)) else { continue };
                if wr.write_all(&out).await.is_err() { break }
            }
            // the client hung up (or sent garbage that ended the reader): woken by the task itself, no polling
            _ = &mut reader => {
                ended = true;
                break;
            }
        }
    }
    reader.abort();
    // a command still being handled on another thread finishes first: nothing of this client follows `on_gone`
    if !ended {
        let _ = reader.await;
    }
    on_gone(id);
}

/// Blocking client for programs without an async runtime (the Settings window).
pub mod blocking {
    use serde::{de::DeserializeOwned, Serialize};
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};

    /// The first line a daemon sends (its snapshot), without sending anything.
    pub fn snapshot<E: DeserializeOwned>(name: &str, timeout: Duration) -> Option<E> {
        let sock = std::os::unix::net::UnixStream::connect(super::runtime_dir().join(format!("{name}.sock"))).ok()?;
        sock.set_read_timeout(Some(timeout)).ok()?;
        let mut line = String::new();
        BufReader::new(sock).read_line(&mut line).ok()?;
        serde_json::from_str(&line).ok()
    }

    /// Connect to `<runtime_dir>/<name>.sock`, send `cmd`, then read events until `pick` returns a value
    /// or `timeout` passes (the snapshot every new client gets first is just another event for `pick`).
    pub fn call<C: Serialize, E: DeserializeOwned, T>(name: &str, cmd: &C, timeout: Duration, mut pick: impl FnMut(E) -> Option<T>) -> Option<T> {
        let mut sock = std::os::unix::net::UnixStream::connect(super::runtime_dir().join(format!("{name}.sock"))).ok()?;
        sock.set_read_timeout(Some(Duration::from_millis(200))).ok()?;
        let mut line = serde_json::to_vec(cmd).ok()?;
        line.push(b'\n');
        sock.write_all(&line).ok()?;
        let mut rd = BufReader::new(sock);
        let deadline = Instant::now() + timeout;
        let mut buf = String::new();
        while Instant::now() < deadline {
            // a timeout in the middle of a line keeps what was read; the buffer is cleared only after a whole line
            match rd.read_line(&mut buf) {
                Ok(0) => return None,
                Ok(_) => {
                    let v = serde_json::from_str::<E>(&buf).ok().and_then(&mut pick);
                    buf.clear();
                    if v.is_some() {
                        return v;
                    }
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => return None,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_folder_becomes_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("kvarts-ipc-perm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_live_socket_is_not_taken_over_but_a_dead_one_is() {
        let path = std::env::temp_dir().join(format!("kvarts-ipc-live-{}.sock", std::process::id()));
        assert!(ensure_free_at(&path, false).is_ok());
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert!(ensure_free_at(&path, false).is_err());
        assert!(ensure_free_at(&path, true).is_ok());
        drop(l);
        assert!(ensure_free_at(&path, false).is_ok());
        std::fs::remove_file(&path).unwrap();
        assert!(is_service_cgroup("0::/user.slice/user@1000.service/session.slice/kvarts-filed.service\n"));
        assert!(!is_service_cgroup("0::/user.slice/user@1000.service/app.slice/app-ghostty-1.scope\n"));
    }

    #[test]
    fn only_the_named_slot_passes() {
        assert!(is_slot(Some("polkit"), "polkit"));
        assert!(is_slot(Some("panel,polkit"), "polkit"));
        assert!(!is_slot(Some("panel"), "polkit"));
        assert!(!is_slot(None, "polkit"));
    }

    /// a slot's client over a real socket pair: what it did not declare neither runs nor arrives
    #[tokio::test]
    async fn a_slot_is_refused_what_its_packages_did_not_declare() {
        let dir = std::env::temp_dir().join(format!("kvarts-ipc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("grants.json"), r#"{"panel": ["windows.read"]}"#).unwrap();
        unsafe { std::env::set_var("KVARTS_RUNTIME_DIR", &dir) };

        let (server, client_end) = UnixStream::pair().unwrap();
        let (events, _) = broadcast::channel::<String>(8);
        let ran = Arc::new(std::sync::Mutex::new(vec![]));
        let got = ran.clone();
        let guard = Guard::<String, String> {
            command: |c| c.starts_with("kill").then_some("windows.control"),
            event: |e, may| (!e.starts_with("secret") || may("notifications.read")).then_some(e),
        };
        let serving = tokio::spawn(client(server, events.subscribe(), Arc::new(|| "hello".to_string()), Arc::new(move |c, _| got.lock().unwrap().push(c)), no_gone(), guard, Some("panel".into()), None, 1));
        let (rd, mut wr) = client_end.into_split();
        let mut lines = BufReader::new(rd).lines();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "\"hello\"");
        wr.write_all(b"\"kill 1\"\n\"next layout\"\n").await.unwrap();
        events.send("secret note".into()).unwrap();
        events.send("window".into()).unwrap();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "\"window\"");
        for _ in 0..100 {
            if !ran.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(*ran.lock().unwrap(), vec!["next layout".to_string()]);
        serving.abort();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_closed_connection_is_reported_after_its_commands() {
        let (server, client_end) = UnixStream::pair().unwrap();
        let (events, _) = broadcast::channel::<String>(8);
        let log = Arc::new(std::sync::Mutex::new(vec![]));
        let (a, b) = (log.clone(), log.clone());
        let guard = Guard::<String, String> { command: |_| None, event: |e, _| Some(e) };
        let on_cmd: OnCommandFrom<String, String> = Arc::new(move |c, from| a.lock().unwrap().push(format!("{} {c}", from.id)));
        let serving = tokio::spawn(client(server, events.subscribe(), Arc::new(|| "hi".to_string()), on_cmd, Arc::new(move |id| b.lock().unwrap().push(format!("{id} gone"))), guard, None, None, 7));
        let (rd, mut wr) = client_end.into_split();
        let mut lines = BufReader::new(rd).lines();
        lines.next_line().await.unwrap();
        wr.write_all(b"\"one\"\n").await.unwrap();
        drop(wr);
        drop(lines);
        tokio::time::timeout(std::time::Duration::from_secs(2), serving).await.unwrap().unwrap();
        assert_eq!(*log.lock().unwrap(), vec!["7 one".to_string(), "7 gone".to_string()]);
    }

    #[tokio::test]
    async fn an_overlong_line_drops_the_client() {
        let (server, client_end) = UnixStream::pair().unwrap();
        let (events, _) = broadcast::channel::<String>(8);
        let guard = Guard::<String, String> { command: |_| None, event: |e, _| Some(e) };
        let serving = tokio::spawn(client(server, events.subscribe(), Arc::new(|| "hi".to_string()), Arc::new(|_, _| {}), no_gone(), guard, None, None, 1));
        let (rd, mut wr) = client_end.into_split();
        let mut lines = BufReader::new(rd).lines();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "\"hi\"");
        wr.write_all(&vec![b'a'; MAX_LINE + 10]).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), serving).await.unwrap().unwrap();
    }
}
