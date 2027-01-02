//! Where a minimised window goes: the taskbar icon.
//!
//! KWin's minimise effects (magic lamp, squash) fly the window to the rectangle the window's
//! `org_kde_plasma_window` has been given with `set_minimized_geometry(panel, x, y, w, h)`. Nothing in
//! KWin's scripting API can set it, and Quickshell does not speak the protocol, so this thread does:
//! it keeps one transparent, input-less surface per output (the "panel" the rectangle is relative to:
//! a layer-shell surface covering the whole output, so the numbers are plain output coordinates) and,
//! when the dock says where a task's icon is (`Command::Icon`), tells KWin for every window of the task.
use crate::{appicon, Shared};
use std::{
    collections::HashMap,
    os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
    sync::{
        mpsc::{channel, Receiver, SendError, Sender},
        Arc,
    },
};
type Rect = (u32, u32, u32, u32);
use wayland_client::{
    globals::{registry_queue_init, GlobalList, GlobalListContents},
    protocol::{wl_buffer, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_surface},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_plasma::plasma_window_management::client::{org_kde_plasma_window, org_kde_plasma_window_management};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

/// what the dock reports: these windows' task icon is at (x, y, w, h) of `output`
pub struct Icon {
    pub ids: Vec<String>,
    pub output: String,
    pub rect: (u32, u32, u32, u32),
}

/// what the daemon tells the lamp thread
pub enum Msg {
    Icon(Icon),
    /// the window is gone: forget everything about it
    Remove(String),
}

struct Panel {
    surface: wl_surface::WlSurface,
    viewport: wp_viewport::WpViewport,
    ready: bool,
}

struct Out {
    wl: wl_output::WlOutput,
    name: String,
    panel: Option<Panel>,
}

struct St {
    compositor: wl_compositor::WlCompositor,
    viewporter: wp_viewporter::WpViewporter,
    layer_shell: zwlr_layer_shell_v1::ZwlrLayerShellV1,
    wm: org_kde_plasma_window_management::OrgKdePlasmaWindowManagement,
    buffer: wl_buffer::WlBuffer,
    outs: Vec<Out>,
    wins: HashMap<String, org_kde_plasma_window::OrgKdePlasmaWindow>,
    /// window uuid -> (output, rect): what to (re)apply when a window or a panel appears
    want: HashMap<String, (String, (u32, u32, u32, u32))>,
    /// window uuid -> how often KWin said "no such window" for it (it may not know a new window yet)
    misses: HashMap<String, u32>,
    /// window uuid -> (output, rect) last sent to KWin through the live window object
    sent: HashMap<String, (String, Rect)>,
    /// outputs already complained about (once each)
    warned: std::collections::HashSet<String>,
    /// window icon updates from `org_kde_plasma_window` (None in unit tests)
    icons: Option<(Arc<Shared>, tokio::runtime::Handle)>,
}

/// the sending end: a message also wakes the lamp thread, which otherwise sleeps in `poll` without a timeout
#[derive(Clone, Debug)]
pub struct Tx {
    tx: Sender<Msg>,
    wake: Arc<OwnedFd>,
}

impl Tx {
    pub fn send(&self, m: Msg) -> Result<(), SendError<Msg>> {
        let r = self.tx.send(m);
        let one = 1u64;
        unsafe { libc::write(self.wake.as_raw_fd(), (&one as *const u64).cast(), 8) };
        r
    }
}

pub fn pair() -> Option<(Tx, Receiver<Msg>)> {
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 {
        return None;
    }
    let (tx, rx) = channel();
    Some((Tx { tx, wake: Arc::new(unsafe { OwnedFd::from_raw_fd(fd) }) }, rx))
}

/// start the Wayland side; the returned sender takes the dock's reports. None: no usable compositor
/// (the minimise effects then fly to wherever KWin falls back to).
pub fn start(sh: Arc<Shared>, rt: tokio::runtime::Handle) -> Option<Tx> {
    let conn = Connection::connect_to_env().map_err(|e| eprintln!("kvarts-wmd: no Wayland display, minimise targets are off: {e}")).ok()?;
    let (tx, rx) = pair()?;
    let wake = tx.wake.clone();
    std::thread::Builder::new()
        .name("lamp".into())
        .spawn(move || {
            let mut conn = Some(conn);
            keep(|| conn.take().map_or_else(|| Connection::connect_to_env().map_err(Into::into), Ok), &rx, &wake, Some((sh, rt)))
        })
        .ok()?;
    Some(tx)
}

/// The daemon outlives a KWin that crashed, so the connection is made again with the next one. The dock starts anew
/// then too; what it reports in between waits in `rx`. The targets of before are dropped: a new KWin gives its
/// windows new ids.
fn keep(mut connect: impl FnMut() -> anyhow::Result<Connection>, rx: &Receiver<Msg>, wake: &OwnedFd, icons: Option<(Arc<Shared>, tokio::runtime::Handle)>) -> ! {
    let mut said = String::new();
    loop {
        if let Err(e) = connect().and_then(|conn| run(conn, rx, wake, icons.clone())) {
            let e = format!("{e:#}");
            if e != said { eprintln!("kvarts-wmd: minimise targets lost KWin, connecting again: {e}"); }
            said = e;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn run(conn: Connection, rx: &Receiver<Msg>, wake: &OwnedFd, icons: Option<(Arc<Shared>, tokio::runtime::Handle)>) -> anyhow::Result<()> {
    let (globals, mut queue) = registry_queue_init::<St>(&conn)?;
    let qh = queue.handle();
    let missing = |what: &str| anyhow::anyhow!("KWin does not offer {what}");
    let compositor: wl_compositor::WlCompositor = globals.bind(&qh, 1..=4, ()).map_err(|_| missing("wl_compositor"))?;
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).map_err(|_| missing("wl_shm"))?;
    let viewporter: wp_viewporter::WpViewporter = globals.bind(&qh, 1..=1, ()).map_err(|_| missing("wp_viewporter"))?;
    let layer_shell: zwlr_layer_shell_v1::ZwlrLayerShellV1 = globals.bind(&qh, 1..=4, ()).map_err(|_| missing("wlr_layer_shell"))?;
    let wm: org_kde_plasma_window_management::OrgKdePlasmaWindowManagement =
        globals.bind(&qh, 1..=18, ()).map_err(|_| missing("org_kde_plasma_window_management"))?;

    // one transparent pixel, stretched over the output by the viewport
    let fd = unsafe { libc::memfd_create(c"kvarts-lamp".as_ptr(), 0) };
    anyhow::ensure!(fd >= 0, "memfd_create failed");
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    anyhow::ensure!(unsafe { libc::ftruncate(fd.as_raw_fd(), 4) } == 0, "ftruncate failed");
    let pool = shm.create_pool(fd.as_fd(), 4, &qh, ());
    let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, &qh, ());
    pool.destroy();

    let mut st = St { compositor, viewporter, layer_shell, wm, buffer, outs: vec![], wins: HashMap::new(), want: HashMap::new(), misses: HashMap::new(), sent: HashMap::new(), warned: Default::default(), icons };
    add_outputs(&globals, &qh, &mut st);
    let mut last_try = std::time::Instant::now();
    loop {
        queue.dispatch_pending(&mut st)?;
        let mut changed = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Icon(i) => {
                    for id in i.ids {
                        st.want.insert(id, (i.output.clone(), i.rect));
                    }
                    changed = true;
                }
                Msg::Remove(id) => {
                    st.want.remove(&id);
                    st.misses.remove(&id);
                    st.sent.remove(&id);
                    if let Some(w) = st.wins.remove(&id) {
                        w.destroy();
                    }
                }
            }
        }
        // also every ~second: a window KWin did not know yet when we asked is asked about again
        if changed || (st.has_pending() && last_try.elapsed() > std::time::Duration::from_millis(1000)) {
            if !changed { last_try = std::time::Instant::now(); }
            st.apply(&qh);
        }
        queue.flush()?;
        if let Some(guard) = queue.prepare_read() {
            let mut p = [
                libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: wake.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            ];
            // sleep until KWin speaks or the dock reports; the retry of unknown windows is the only timer, and only while there are any
            let timeout = if !st.has_pending() { -1 } else { 1000i64.saturating_sub(last_try.elapsed().as_millis() as i64).max(0) as i32 };
            unsafe { libc::poll(p.as_mut_ptr(), 2, timeout) };
            if p[1].revents != 0 {
                let mut n = 0u64;
                unsafe { libc::read(wake.as_raw_fd(), (&mut n as *mut u64).cast(), 8) };
            }
            if p[0].revents & libc::POLLIN != 0 {
                guard.read()?;
            } else {
                drop(guard);
            }
        }
    }
}

fn add_outputs(globals: &GlobalList, qh: &QueueHandle<St>, st: &mut St) {
    let list: Vec<(u32, u32)> = globals.contents().clone_list().iter().filter(|g| g.interface == "wl_output").map(|g| (g.name, g.version)).collect();
    for (name, version) in list {
        bind_output(&globals.registry().clone(), name, version, qh, st);
    }
}

fn bind_output(reg: &wl_registry::WlRegistry, name: u32, version: u32, qh: &QueueHandle<St>, st: &mut St) {
    let idx = st.outs.len();
    let wl = reg.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, idx);
    st.outs.push(Out { wl, name: String::new(), panel: None });
}

impl St {
    /// a panel for an output as soon as its name is known
    fn make_panel(&mut self, idx: usize, qh: &QueueHandle<St>) {
        if self.outs[idx].panel.is_some() || self.outs[idx].name.is_empty() {
            return;
        }
        let surface = self.compositor.create_surface(qh, ());
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        let layer = self.layer_shell.get_layer_surface(&surface, Some(&self.outs[idx].wl), zwlr_layer_shell_v1::Layer::Background, "kvarts-lamp".into(), qh, (idx, surface.clone()));
        use zwlr_layer_surface_v1::Anchor;
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::None);
        layer.set_size(0, 0);
        let empty = self.compositor.create_region(qh, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        surface.commit();
        self.outs[idx].panel = Some(Panel { surface, viewport, ready: false });
    }

    /// whether any wanted target still needs to be sent (or re-tried after Unmapped)
    fn has_pending(&self) -> bool {
        self.want.iter().any(|(id, target)| !self.wins.contains_key(id) || self.sent.get(id) != Some(target))
    }

    /// tell KWin, for every window we know a target for, where its taskbar entry is
    fn apply(&mut self, qh: &QueueHandle<St>) {
        if !self.has_pending() {
            return;
        }
        let want: Vec<(String, (String, Rect))> = self.want.iter().filter(|(id, target)| !self.wins.contains_key(*id) || self.sent.get(*id) != Some(*target)).map(|(k, v)| (k.clone(), v.clone())).collect();
        for (id, (output, rect)) in want {
            let (x, y, w, h) = rect;
            // a monitor that was unplugged leaves its entry behind, without a panel
            let Some(out) = self.outs.iter().filter(|o| o.name == output).max_by_key(|o| o.panel.is_some()) else {
                if self.warned.insert(output.clone()) { eprintln!("kvarts-wmd: lamp: no output named {output}, minimise target dropped"); }
                continue;
            };
            let Some(panel) = out.panel.as_ref() else {
                if self.warned.insert(output.clone()) { eprintln!("kvarts-wmd: lamp: output {output} has no panel, minimise target dropped"); }
                continue;
            };
            if !panel.ready { continue }
            // same window object, same rectangle: KWin already has it
            if self.wins.contains_key(&id) && self.sent.get(&id).is_some_and(|(o, r)| o == &output && r == &rect) { continue }
            if std::env::var_os("KVARTS_LAMP_DEBUG").is_some() { eprintln!("kvarts-wmd: lamp {id} -> {output} {x},{y} {w}x{h}"); }
            let win = self.wins.entry(id.clone()).or_insert_with(|| self.wm.get_window_by_uuid(format!("{{{id}}}"), qh, id.clone())   /* KWin writes uuids in braces */);
            win.set_minimized_geometry(&panel.surface, x, y, w, h);
            self.sent.insert(id.clone(), (output, rect));
            self.misses.entry(id).or_insert(0);
        }
    }
}

// ---- protocol plumbing ---------------------------------------------------------------------------

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for St {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &GlobalListContents, _: &Connection, qh: &QueueHandle<Self>) {
        // a monitor plugged in later
        if let wl_registry::Event::Global { name, interface, version } = e {
            if interface == "wl_output" && !st.outs.is_empty() {
                bind_output(reg, name, version, qh, st);
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, usize> for St {
    fn event(st: &mut Self, _: &wl_output::WlOutput, e: wl_output::Event, idx: &usize, _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = e {
            if std::env::var_os("KVARTS_LAMP_DEBUG").is_some() { eprintln!("kvarts-wmd: lamp output {name}"); }
            st.outs[*idx].name = name;
            st.make_panel(*idx, qh);
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, (usize, wl_surface::WlSurface)> for St {
    fn event(st: &mut Self, layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, e: zwlr_layer_surface_v1::Event, data: &(usize, wl_surface::WlSurface), _: &Connection, qh: &QueueHandle<Self>) {
        match e {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                let (idx, surface) = data;
                if let Some(p) = st.outs[*idx].panel.as_mut() {
                    p.viewport.set_destination(width.max(1) as i32, height.max(1) as i32);
                    surface.attach(Some(&st.buffer), 0, 0);
                    surface.commit();
                    p.ready = true;
                }
                if std::env::var_os("KVARTS_LAMP_DEBUG").is_some() { eprintln!("kvarts-wmd: lamp panel {} configured {width}x{height}", st.outs[data.0].name); }
                st.apply(qh);
            }
            zwlr_layer_surface_v1::Event::Closed => {
                // the output went away
                if let Some(o) = st.outs.get_mut(data.0) {
                    o.panel = None;
                    let name = o.name.clone();
                    st.sent.retain(|_, (out, _)| *out != name);
                }
                layer.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<org_kde_plasma_window_management::OrgKdePlasmaWindowManagement, ()> for St {
    fn event(
        st: &mut Self,
        wm: &org_kde_plasma_window_management::OrgKdePlasmaWindowManagement,
        e: org_kde_plasma_window_management::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let org_kde_plasma_window_management::Event::WindowWithUuid { uuid, .. } = e {
            let id = uuid.trim_matches(|c| c == '{' || c == '}').to_string();
            if !id.is_empty() && !st.wins.contains_key(&id) {
                let win = wm.get_window_by_uuid(uuid, qh, id.clone());
                st.wins.insert(id, win);
            }
        }
    }
}

impl Dispatch<org_kde_plasma_window::OrgKdePlasmaWindow, String> for St {
    fn event(st: &mut Self, win: &org_kde_plasma_window::OrgKdePlasmaWindow, e: org_kde_plasma_window::Event, id: &String, _: &Connection, _: &QueueHandle<Self>) {
        match e {
            org_kde_plasma_window::Event::ThemedIconNameChanged { name } => {
                if let Some((sh, _)) = &st.icons {
                    appicon::set_compositor_themed(sh, id, &name);
                }
            }
            org_kde_plasma_window::Event::IconChanged => {
                if let Some((sh, rt)) = &st.icons {
                    let mut fds = [0; 2];
                    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } == 0 {
                        let read_fd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
                        let write_fd = unsafe { OwnedFd::from_raw_fd(fds[1]) };
                        win.get_icon(write_fd.as_fd());
                        drop(write_fd);
                        appicon::read_compositor_icon(sh.clone(), rt, id.clone(), read_fd);
                    }
                }
            }
            org_kde_plasma_window::Event::Unmapped => {
                // KWin does not know this window (yet), or it is gone: keep the target and ask again a few
                // times, then give up
                if let Some(old) = st.wins.remove(id) {
                    old.destroy();
                } else {
                    win.destroy();
                }
                st.sent.remove(id);
                if st.want.contains_key(id) {
                    let n = st.misses.entry(id.clone()).or_insert(0);
                    *n += 1;
                    if *n >= 6 {
                        st.want.remove(id);
                        st.misses.remove(id);
                        st.sent.remove(id);
                    }
                }
            }
            _ => {}
        }
    }
}

macro_rules! ignore {
    ($($ty:ty),* $(,)?) => {$(
        impl Dispatch<$ty, ()> for St {
            fn event(_: &mut Self, _: &$ty, _: <$ty as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore!(
    wl_compositor::WlCompositor,
    wl_shm::WlShm,
    wl_shm_pool::WlShmPool,
    wl_buffer::WlBuffer,
    wl_region::WlRegion,
    wl_surface::WlSurface,
    wp_viewporter::WpViewporter,
    wp_viewport::WpViewport,
    zwlr_layer_shell_v1::ZwlrLayerShellV1,
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn a_lost_compositor_is_connected_to_again() {
        let (_tx, rx) = pair().unwrap();
        let wake = _tx.wake.clone();
        let (seen, tries) = channel();
        std::thread::spawn(move || {
            keep(
                || {
                    // a compositor that dies at once: its end of the socket is closed
                    let (ours, _) = UnixStream::pair()?;
                    let _ = seen.send(());
                    Ok(Connection::from_socket(ours)?)
                },
                &rx,
                &wake,
                None,
            )
        });
        for _ in 0..3 {
            tries.recv_timeout(std::time::Duration::from_secs(5)).expect("it gave up");
        }
    }
}
