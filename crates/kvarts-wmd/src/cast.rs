//! Screen streams of KWin (`zkde_screencast_unstable_v1`), for the ScreenCast portal and for `cast.sock`.
//!
//! `cast.sock` is how `kvarts-recordd` gets the picture: KWin only lets the window manager daemon ask for one, and
//! the recorder must not need a portal dialog for every replay. One connection holds one stream; when it closes,
//! the stream ends. Nobody but the recorder is served: a stream started here shows no question to the user.

use crate::{portal::ask_screen_pick, privacy};
use anyhow::{bail, Context, Result};
use kvarts_proto::{CastCommand, CastEvent, CastTarget, ScreenPickResult, ScreencastKind};
use std::{
    collections::HashMap,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_output::{self, WlOutput}, wl_registry},
    Connection as WlConnection, Dispatch, EventQueue, Proxy, QueueHandle,
};
use wayland_protocols_plasma::screencast::v1::client::{
    zkde_screencast_stream_unstable_v1::{self, ZkdeScreencastStreamUnstableV1},
    zkde_screencast_unstable_v1::{Pointer, ZkdeScreencastUnstableV1},
};

pub fn pointer_mode(cursor_mode: u32) -> Pointer {
    match cursor_mode {
        1 => Pointer::Hidden,
        4 => Pointer::Metadata,
        _ => Pointer::Embedded,
    }
}

/// a running stream; dropping it ends it
pub struct Stream {
    stop: Arc<OwnedFd>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe { libc::eventfd_write(self.stop.as_raw_fd(), 1) };
    }
}

pub struct Opened {
    pub node: u32,
    /// as the portal counts: 1 = monitor, 2 = window
    pub source_type: u32,
    /// 0 for a window: KWin does not say
    pub w: i32,
    pub h: i32,
}

struct State {
    outputs: Vec<(WlOutput, String, i32, i32)>,
    node: Option<u32>,
    failed: Option<String>,
    closed: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &WlConnection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore ZkdeScreencastUnstableV1);

impl Dispatch<WlOutput, usize> for State {
    fn event(
        st: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        &idx: &usize,
        _: &WlConnection,
        _: &QueueHandle<Self>,
    ) {
        let Some(slot) = st.outputs.get_mut(idx) else { return };
        match event {
            wl_output::Event::Name { name } => slot.1 = name,
            wl_output::Event::Mode { width, height, flags, .. } => {
                if flags.into_result().is_ok_and(|f| f.contains(wl_output::Mode::Current)) {
                    slot.2 = width;
                    slot.3 = height;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, ()> for State {
    fn event(
        st: &mut Self,
        _: &ZkdeScreencastStreamUnstableV1,
        event: zkde_screencast_stream_unstable_v1::Event,
        _: &(),
        _: &WlConnection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zkde_screencast_stream_unstable_v1::Event::Created { node } => st.node = Some(node),
            zkde_screencast_stream_unstable_v1::Event::Failed { error } => st.failed = Some(error),
            zkde_screencast_stream_unstable_v1::Event::Closed => st.closed = true,
            _ => {}
        }
    }
}

/// wait for the compositor (or for `stop`); false = stopped or out of time
fn wait(conn: &WlConnection, queue: &mut EventQueue<State>, st: &mut State, stop: &OwnedFd, until: Option<Instant>) -> Result<bool> {
    if queue.dispatch_pending(st).context("dispatch")? > 0 {
        return Ok(true);
    }
    conn.flush().context("wayland flush")?;
    let Some(guard) = conn.prepare_read() else { return Ok(true) };
    let ms = match until {
        Some(t) => match t.checked_duration_since(Instant::now()) {
            Some(d) => d.as_millis() as i32 + 1,
            None => return Ok(false),
        },
        None => -1,
    };
    let fd = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    let mut fds = [fd(guard.connection_fd().as_raw_fd()), fd(stop.as_raw_fd())];
    let n = unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) };
    if fds[1].revents != 0 {
        return Ok(false);
    }
    if n > 0 {
        guard.read().context("the compositor is gone")?;
        queue.dispatch_pending(st).context("dispatch")?;
    }
    Ok(true)
}

struct Live {
    conn: WlConnection,
    queue: EventQueue<State>,
    st: State,
    stream: ZkdeScreencastStreamUnstableV1,
}

fn start(picked: ScreenPickResult, pointer: Pointer, stop: &OwnedFd) -> Result<(Live, Opened)> {
    let conn = WlConnection::connect_to_env().context("wayland connect")?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).context("registry")?;
    let qh = queue.handle();
    let sc: ZkdeScreencastUnstableV1 = globals.bind(&qh, 1..=4, ()).context("zkde_screencast_unstable_v1")?;

    let out_globals: Vec<(u32, u32)> = globals.contents().with_list(|list| {
        list.iter().filter(|g| g.interface == WlOutput::interface().name).map(|g| (g.name, g.version.min(4))).collect()
    });
    let mut st = State { outputs: Vec::with_capacity(out_globals.len()), node: None, failed: None, closed: false };
    for (idx, (name, ver)) in out_globals.into_iter().enumerate() {
        let obj = globals.registry().bind::<WlOutput, _, _>(name, ver, &qh, idx);
        st.outputs.push((obj, String::new(), 0, 0));
    }
    queue.roundtrip(&mut st).context("outputs roundtrip")?;

    let ptr = pointer as u32;
    let (stream, source_type, w, h) = match picked {
        ScreenPickResult::Output { name } => {
            let (out, _, w, h) = st.outputs.iter().find(|(_, n, _, _)| n == &name).with_context(|| format!("output {name} not found"))?;
            (sc.stream_output(out, ptr, &qh, ()), 1, *w, *h)
        }
        ScreenPickResult::Window { id, .. } => {
            let uuid = if id.starts_with('{') { id } else { format!("{{{id}}}") };
            (sc.stream_window(uuid, ptr, &qh, ()), 2, 0, 0)
        }
        ScreenPickResult::Region { x, y, w, h, .. } => {
            // no video encoder takes an odd size
            let (ew, eh) = (w.max(2) & !1, h.max(2) & !1);
            (sc.stream_region(x, y, ew as u32, eh as u32, 1.0, ptr, &qh, ()), 1, ew as i32, eh as i32)
        }
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while st.node.is_none() && st.failed.is_none() && !st.closed && wait(&conn, &mut queue, &mut st, stop, Some(deadline))? {}
    if let Some(e) = st.failed.take() {
        bail!("screencast failed: {e}");
    }
    let node = st.node.context("no PipeWire node from KWin")?;
    Ok((Live { conn, queue, st, stream }, Opened { node, source_type, w, h }))
}

/// Start a stream. `on_closed` runs when KWin ends it (the window or the monitor is gone), not when it is dropped.
pub async fn open(picked: ScreenPickResult, pointer: Pointer, on_closed: impl FnOnce() + Send + 'static) -> Result<(Opened, Stream)> {
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error()).context("eventfd");
    }
    let stop = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
    // also ends the thread when the caller goes away while KWin is still answering
    let stream = Stream { stop: stop.clone() };
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || match start(picked, pointer, &stop) {
        Ok((mut live, opened)) => {
            let _ = tx.send(Ok(opened));
            // the thread sleeps until the compositor says something or the stream is dropped
            let stopped = loop {
                match wait(&live.conn, &mut live.queue, &mut live.st, &stop, None) {
                    Ok(true) if !live.st.closed => {}
                    Ok(false) => break true,
                    _ => break false,
                }
            };
            live.stream.close();
            let _ = live.conn.flush();
            if !stopped {
                on_closed();
            }
        }
        Err(e) => {
            let _ = tx.send(Err(e));
        }
    });
    Ok((rx.await.context("the stream thread ended")??, stream))
}

// ---- cast.sock --------------------------------------------------------------

/// What the recorder is told about the choice: it tells it to every program that shows a recording, and what is written
/// in the title of a window is none of their business. The size is the one of the stream.
fn shown(picked: &ScreenPickResult) -> ScreenPickResult {
    match picked.clone() {
        ScreenPickResult::Window { id, output, .. } => ScreenPickResult::Window { id, title: String::new(), output },
        ScreenPickResult::Region { output, x, y, w, h } => ScreenPickResult::Region { output, x, y, w: w.max(2) & !1, h: h.max(2) & !1 },
        o => o,
    }
}

/// the program a client must be: a stream here starts without asking the user
const RECORDER: &str = "kvarts-recordd";

fn is_recorder(exe: &str) -> bool {
    // the running daemon after an update: its file was replaced
    let exe = exe.strip_suffix(" (deleted)").unwrap_or(exe);
    std::path::Path::new(exe).file_name().is_some_and(|n| n == RECORDER)
}

enum Lease {
    /// being opened, or the user is choosing; a second `Open` is refused
    Opening,
    Open(#[allow(dead_code)] Stream, #[allow(dead_code)] privacy::Listed),
}

pub fn spawn() {
    tokio::spawn(async {
        let leases: Arc<Mutex<HashMap<u64, Lease>>> = Default::default();
        let (events, _) = tokio::sync::broadcast::channel::<CastEvent>(4);
        let gone: kvarts_ipc::OnGone = {
            let leases = leases.clone();
            Arc::new(move |id| {
                leases.lock().unwrap().remove(&id);
            })
        };
        let on_cmd: kvarts_ipc::OnCommandFrom<CastCommand, CastEvent> = Arc::new(move |CastCommand::Open { target, cursor, replay }, from| {
            let exe = from.pid.and_then(|p| std::fs::read_link(format!("/proc/{p}/exe")).ok());
            if from.slot.is_some() || !exe.is_some_and(|e| is_recorder(&e.to_string_lossy())) {
                eprintln!("kvarts-wmd: refused a client of cast.sock: not {RECORDER}");
                return from.send(CastEvent::Failed { error: "refused".into() });
            }
            if leases.lock().unwrap().contains_key(&from.id) {
                return from.send(CastEvent::Failed { error: "this connection has a stream already".into() });
            }
            leases.lock().unwrap().insert(from.id, Lease::Opening);
            let (leases, from) = (leases.clone(), from.clone());
            tokio::spawn(async move {
                let picked = match target {
                    CastTarget::Output { name } => Some(ScreenPickResult::Output { name }),
                    CastTarget::Ask { modes } => ask_screen_pick(modes, "", String::new(), None, true).await,
                };
                let end = |e| {
                    leases.lock().unwrap().remove(&from.id);
                    from.send(e);
                };
                let Some(picked) = picked else { return end(CastEvent::Cancelled) };
                let kind = if replay { ScreencastKind::Replay } else { ScreencastKind::Recording };
                let seen = privacy::target(&picked);
                let what = Some(shown(&picked));
                let closed = from.clone();
                let ended = leases.clone();
                match open(picked, if cursor { Pointer::Embedded } else { Pointer::Hidden }, move || {
                    // the recorder may keep the connection to finish the file: the picture is over now
                    ended.lock().unwrap().remove(&closed.id);
                    closed.send(CastEvent::Closed)
                }).await {
                    Ok((o, stream)) => {
                        // the client may have left while KWin was answering: then the stream is dropped here
                        if let Some(l) = leases.lock().unwrap().get_mut(&from.id) {
                            *l = Lease::Open(stream, privacy::add(kind, "", seen, None));
                            from.send(CastEvent::Opened { node: o.node, width: o.w, height: o.h, what });
                        }
                    }
                    Err(e) => end(CastEvent::Failed { error: format!("{e:#}") }),
                }
            });
        });
        if let Err(e) = kvarts_ipc::serve_clients("cast", events, Arc::new(|| CastEvent::Ready), on_cmd, gone).await {
            eprintln!("kvarts-wmd: cast.sock: {e:#}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_modes_of_the_portal() {
        assert_eq!(pointer_mode(1), Pointer::Hidden);
        assert_eq!(pointer_mode(2), Pointer::Embedded);
        assert_eq!(pointer_mode(4), Pointer::Metadata);
    }

    #[test]
    fn titles_stay_here() {
        let w = ScreenPickResult::Window { id: "a".into(), title: "secret".into(), output: "DP-1".into() };
        assert_eq!(shown(&w), ScreenPickResult::Window { id: "a".into(), title: String::new(), output: "DP-1".into() });
    }

    #[test]
    fn only_the_recorder_gets_a_stream() {
        assert!(is_recorder("/home/u/.local/bin/kvarts-recordd"));
        assert!(is_recorder("/usr/bin/kvarts-recordd (deleted)"));
        assert!(!is_recorder("/usr/bin/qs"));
        assert!(!is_recorder("/tmp/kvarts-recordd/other"));
    }
}
