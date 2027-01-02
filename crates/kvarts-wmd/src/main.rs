//! kvarts-wmd — bridges KWin's window list (via a KWin script) to shell modules.
//!
//!   KWin script --D-Bus--> kvarts-wmd --JSON lines on unix socket--> shell (Quickshell, CLI, ...)
//!   shell commands travel back the same way; the script long-polls `NextCommand`.
mod appicon;
mod appmenu;
mod brightness;
mod exeicon;
mod hide;
mod keyboard;
mod keys;
mod lamp;
mod menu;
mod outputs;
mod plasma_out;
mod pick;
mod cameras;
mod cast;
mod effect;
mod game;
mod glass;
mod portal;
mod privacy;
mod reopen;
mod search;
mod sight;
mod snow;
mod thumbs;
use anyhow::{Context, Result};
use kvarts_proto::{Command, Desktop, Event, Layout, Place, Window};
use std::{collections::VecDeque, path::PathBuf, sync::{Arc, Mutex as StdMutex}, time::Duration};
use tokio::sync::{broadcast, mpsc, Mutex};
use zbus::{interface, proxy, Connection};

#[derive(Default)]
struct State {
    windows: Vec<Window>,
    active: String,
    layout: u32,
    layouts: Vec<Layout>,
    pointer: String,   // the screen under the pointer, "" until the script says
    // ids of removed windows, newest last. zbus runs each call in its own task, so the script's last Upsert of a
    // closing window can be handled after its Remove, and would bring the window back for good
    gone: VecDeque<String>,
    expected: Vec<Place>,   // see Event::Expected
    desktops: Vec<Desktop>,
    current_desktop: String,
}

impl State {
    fn snapshot(&self) -> Event {
        Event::Snapshot {
            windows: self.windows.clone(),
            active: self.active.clone(),
            current_layout: self.layout,
            layouts: self.layouts.clone(),
            pointer: self.pointer.clone(),
            expected: self.expected.clone(),
            desktops: self.desktops.clone(),
            current_desktop: self.current_desktop.clone(),
        }
    }
    /// this window is where one of the expected ones was to be: the rest, if that changed anything
    fn arrived(&mut self, w: &Window) -> Option<Event> {
        let i = self.expected.iter().position(|p| p.app == w.app && p.output == w.output && (p.x, p.y, p.w, p.h) == (w.x, w.y, w.w, w.h))?;
        self.expected.remove(i);
        Some(Event::Expected { places: self.expected.clone() })
    }
    fn expect_none(&mut self) -> Option<Event> {
        (!std::mem::take(&mut self.expected).is_empty()).then(|| Event::Expected { places: Vec::new() })
    }
}

struct Shared {
    state: StdMutex<State>,
    events: broadcast::Sender<Event>,
    cmd_tx: mpsc::Sender<Queued>,
    lamp: std::sync::OnceLock<lamp::Tx>,
    poll: StdMutex<std::time::Instant>,   // last time the KWin script asked for a command
}

/// a command waiting for the KWin script
struct Queued { at: tokio::time::Instant, json: String }
impl From<String> for Queued {
    fn from(json: String) -> Self { Queued { at: tokio::time::Instant::now(), json } }
}
/// A click the script did not take in this time is forgotten: windows must not jump long after it.
const STALE: Duration = Duration::from_secs(5);
/// a working script asks for the next command at once after taking one; without that for so long it is dead
const ANSWER: Duration = Duration::from_secs(2);

/// The name the script runs under in KWin. Not the id of its package (`kvarts-wm`): on every `reconfigure` KWin
/// unloads each installed script that kwinrc does not enable, so any change of KWin's settings took the bridge away.
const SCRIPT: &str = "kvarts-wm-bridge";
/// names a script of an earlier kvarts-wmd may still run under
const OLD_SCRIPT: &str = "kvarts-wm";

struct WmService {
    sh: Arc<Shared>,
    cmd_rx: Mutex<mpsc::Receiver<Queued>>,
}

/// Windows created by a Kvarts UI slot (Quickshell) carry `org.quickshell` as their Wayland app_id.
/// Identify the `file-manager` windows (hosted in `file-manager` or consolidated `aux` slot) so the
/// taskbar groups them under `kvarts-files.desktop` with the Kvarts Files icon.
fn rebrand_slot_window(w: &mut Window) {
    if w.pid == 0 || (w.wm_class != "org.quickshell" && w.app != "org.quickshell") {
        return;
    }
    static CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u32, bool>>> =
        std::sync::LazyLock::new(Default::default);
    let is_fm_slot = {
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&cached) = cache.get(&w.pid) {
            cached
        } else {
            let Ok(raw) = std::fs::read(format!("/proc/{}/environ", w.pid)) else { return };
            let v = raw
                .split(|&b| b == 0)
                .any(|entry| entry == b"KVARTS_SLOT=file-manager" || entry == b"KVARTS_SLOT=aux");
            if cache.len() >= 128 {
                cache.clear();
            }
            cache.insert(w.pid, v);
            v
        }
    };
    if is_fm_slot && !w.title.starts_with("kvarts-") {
        w.app = "kvarts-files".into();
        w.wm_class = "kvarts-files".into();
    }
}

#[interface(name = "org.kvarts.Wm")]
impl WmService {
    async fn reset(&self, windows_json: String, active: String) {
        let mut windows: Vec<Window> = serde_json::from_str(&windows_json).unwrap_or_default();
        for w in &mut windows {
            rebrand_slot_window(w);
            appicon::set(&self.sh, w);
            w.game = game::is(w, None);
            // hidden or not was settled when the window opened; only who did it is worked out again
            hide::judge(w, None);
        }
        let mut st = self.sh.state.lock().unwrap();
        st.windows = windows;
        st.active = active;
        let _ = self.sh.events.send(st.snapshot());
        hide::greet(&self.sh);
        snow::kwin_is_back();
        glass::kwin_is_back();
    }
    async fn upsert(&self, window_json: String) {
        let Ok(mut w) = serde_json::from_str::<Window>(&window_json) else { return };
        rebrand_slot_window(&mut w);
        appicon::set(&self.sh, &mut w);
        let before = self.sh.state.lock().unwrap().windows.iter().find(|x| x.id == w.id).cloned();
        w.game = game::is(&w, before.as_ref());
        let late = hide::judge(&mut w, before.as_ref());
        let mut st = self.sh.state.lock().unwrap();
        if st.gone.contains(&w.id) { return }
        match st.windows.iter_mut().find(|x| x.id == w.id) {
            Some(x) if *x == w => return,
            Some(x) => *x = w.clone(),
            None => st.windows.push(w.clone()),
        }
        if late { hide::send(&self.sh, vec![w.id.clone()], true); }
        let arrived = st.arrived(&w);
        let _ = self.sh.events.send(Event::Upsert { window: w });
        if let Some(e) = arrived { let _ = self.sh.events.send(e); }
    }
    async fn remove(&self, id: String) {
        let mut st = self.sh.state.lock().unwrap();
        let removed_pid = st.windows.iter().find(|w| w.id == id).map(|w| w.pid).unwrap_or(0);
        st.windows.retain(|w| w.id != id);
        if removed_pid > 0 && !st.windows.iter().any(|w| w.pid == removed_pid) {
            appmenu::forget_pid(removed_pid);
        }
        // KWin never reuses a window id; only the recent ones can still have a call on the way
        if st.gone.len() == 256 { st.gone.pop_front(); }
        st.gone.push_back(id.clone());
        if let Some(l) = self.sh.lamp.get() { let _ = l.send(lamp::Msg::Remove(id.clone())); }
        appicon::remove(&id);
        let _ = self.sh.events.send(Event::Remove { id });
    }
    async fn active(&self, id: String) {
        let mut st = self.sh.state.lock().unwrap();
        if st.active != id {
            st.active = id.clone();
            let _ = self.sh.events.send(Event::Active { id });
        }
    }
    async fn pointer(&self, output: String) {
        let mut st = self.sh.state.lock().unwrap();
        if st.pointer != output {
            st.pointer = output.clone();
            let _ = self.sh.events.send(Event::Pointer { output });
        }
    }
    async fn desktops(&self, desktops_json: String, current: String) {
        let Ok(desktops) = serde_json::from_str::<Vec<Desktop>>(&desktops_json) else { return };
        let mut st = self.sh.state.lock().unwrap();
        if st.desktops != desktops || st.current_desktop != current {
            st.desktops = desktops.clone();
            st.current_desktop = current.clone();
            let _ = self.sh.events.send(Event::Desktops { current, desktops });
        }
    }
    async fn shortcut(&self, name: String, output: String) {
        let _ = self.sh.events.send(Event::Shortcut { name, output });
    }
    /// kwin/mouse: a window binding was used on a layer window of the shell
    async fn surface(&self, serial: u32, act: String, x: f64, y: f64, output: String) {
        let _ = self.sh.events.send(Event::Surface { serial, act, x, y, output });
    }
    /// kwin/shake: the pointer was shaken during a drag; the shelf comes to it
    async fn shaken(&self, x: f64, y: f64, output: String) {
        tokio::task::spawn_blocking(move || {
            let cmd = kvarts_proto::FileCommand::ShelfShow { open: Some(true), x, y, output };
            // the first line says that it is connected, and by then the command is on its way
            kvarts_ipc::blocking::call::<_, kvarts_proto::FileEvent, ()>("files", &cmd, Duration::from_secs(1), |_| Some(()));
        });
    }
    /// the answer to `sight::ask`
    async fn sight(&self, windows_json: String) { sight::answer(&windows_json); }
    /// the answer to `menu::spot`
    async fn menu(&self, spot_json: String) { menu::answer(&spot_json); }
    /// Long poll for the KWin script; "" = keep-alive (D-Bus calls time out at 25 s).
    async fn next_command(&self) -> String {
        *self.sh.poll.lock().unwrap() = std::time::Instant::now();
        // a poll that was already waiting when the script was reloaded belongs to the dead script: it must
        // not swallow the next command, so a reload releases it
        let reloaded = RELOAD.notified();
        tokio::pin!(reloaded);
        reloaded.as_mut().enable();
        // the lock is taken inside the select too: a stale poll still holding it must not keep a reload waiting
        // (the whole wait, lock included, stays under 20 s: D-Bus drops a call at 25 s and the script then stops polling)
        let next = tokio::time::timeout(Duration::from_secs(20), async {
            let mut rx = self.cmd_rx.lock().await;
            loop {
                match rx.recv().await {
                    Some(c) if c.at.elapsed() > STALE => eprintln!("kvarts-wmd: a command waited too long, dropped"),
                    c => break c.map(|c| c.json),
                }
            }
        });
        // `poll` is not stamped here: a dead script's last poll also ends, and would pass for a sign of life
        tokio::select! {
            c = next => match c { Ok(Some(c)) => c, _ => String::new() },
            _ = reloaded => String::new(),
        }
    }
}

#[proxy(interface = "org.kde.kwin.Effects", default_service = "org.kde.KWin", default_path = "/Effects")]
trait Effects {
    #[zbus(name = "isEffectLoaded")]
    fn is_effect_loaded(&self, name: &str) -> zbus::Result<bool>;
    #[zbus(name = "loadEffect")]
    fn load_effect(&self, name: &str) -> zbus::Result<bool>;
    #[zbus(name = "unloadEffect")]
    fn unload_effect(&self, name: &str) -> zbus::Result<()>;
    #[zbus(name = "reconfigureEffect")]
    fn reconfigure_effect(&self, name: &str) -> zbus::Result<()>;
}

#[proxy(interface = "org.kde.kwin.Scripting", default_service = "org.kde.KWin", default_path = "/Scripting")]
trait Scripting {
    #[zbus(name = "loadScript")]
    fn load_script(&self, path: &str, name: &str) -> zbus::Result<i32>;
    #[zbus(name = "isScriptLoaded")]
    fn is_script_loaded(&self, name: &str) -> zbus::Result<bool>;
    #[zbus(name = "unloadScript")]
    fn unload_script(&self, name: &str) -> zbus::Result<bool>;
}

#[proxy(interface = "org.kde.kwin.Script", default_service = "org.kde.KWin")]
trait Script {
    #[zbus(name = "run")]
    fn run(&self) -> zbus::Result<()>;
}

fn script_path() -> PathBuf {
    if let Ok(p) = std::env::var("KVARTS_WM_SCRIPT") {
        return p.into();
    }
    for base in [
        dirs_home().join(".local/share/kwin/scripts"),
        "/usr/share/kwin/scripts".into(),
    ] {
        let p = base.join("kvarts-wm/contents/code/main.js");
        if p.exists() {
            return p;
        }
    }
    dirs_home().join("kvarts/kwin/scripts/kvarts-wm/contents/code/main.js")
}
fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// SIGKILL the processes behind these windows. Only windows we know, so a socket client cannot pick pids.
fn kill(sh: &Shared, ids: &[String]) {
    let st = sh.state.lock().unwrap();
    let me = std::process::id();
    let mut pids: Vec<u32> = st.windows.iter().filter(|w| ids.contains(&w.id)).map(|w| w.pid).filter(|&p| p > 1 && p != me && p <= i32::MAX as u32).collect();
    pids.sort_unstable();
    pids.dedup();
    for p in pids {
        unsafe { libc::kill(p as i32, libc::SIGKILL) };
    }
}

static RELOAD: tokio::sync::Notify = tokio::sync::Notify::const_new();
/// when the last command was queued for the script; the watchdog sees to it that the script reacts
static CLICKED: StdMutex<Option<std::time::Instant>> = StdMutex::new(None);
static CLICK: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// KWin can accept the connection but sit on the reply while it is still starting: never wait forever.
async fn load_script(conn: &Connection) -> Result<()> {
    // KWin's start and the watchdog may both ask for it: two scripts would take each other's commands
    static ONE: Mutex<()> = Mutex::const_new(());
    let _one = ONE.lock().await;
    tokio::time::timeout(Duration::from_secs(6), load_script_inner(conn)).await.context("KWin did not answer in time")?
}

async fn load_script_inner(conn: &Connection) -> Result<()> {
    let sc = ScriptingProxy::new(conn).await?;
    RELOAD.notify_waiters();
    let mut replaced = false;
    for name in [SCRIPT, OLD_SCRIPT] {
        // anything but a clear "there was none" counts as an old script on its way out
        replaced |= !matches!(sc.unload_script(name).await, Ok(false));
    }
    // KWin drops the old script asynchronously: give it time to go before the next one takes the name
    // (at login there is none, and the taskbar waits for this script: no pauses then)
    for _ in 0..20 {
        if !replaced { break; }
        if !matches!(sc.is_script_loaded(SCRIPT).await, Ok(true)) && !matches!(sc.is_script_loaded(OLD_SCRIPT).await, Ok(true)) { break; }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if replaced { tokio::time::sleep(Duration::from_millis(1200)).await; }
    let path = script_path();
    let id = sc
        .load_script(path.to_str().context("path")?, SCRIPT)
        .await
        .with_context(|| format!("loadScript {}", path.display()))?;
    // a short pause between loading and running, so KWin has the script set up
    if replaced { tokio::time::sleep(Duration::from_millis(500)).await; }
    ScriptProxy::builder(conn)
        .path(format!("/Scripting/Script{id}"))?
        .build()
        .await?
        .run()
        .await?;
    eprintln!("kvarts-wmd: KWin script loaded ({}, id {id})", path.display());
    Ok(())
}

/// Why the script has to be loaded again, if it has to. `loaded`: KWin's answer, None = it gave none;
/// `poll`: when the script last asked for a command; `clicked`: when the command being checked was queued.
fn script_fault(loaded: Option<bool>, poll: std::time::Instant, clicked: Option<std::time::Instant>) -> Option<&'static str> {
    match loaded {
        Some(false) => Some("KWin dropped the script"),
        Some(true) if clicked.is_some_and(|at| poll <= at) => Some("the script did not react to a command"),
        // it asks at least every 20 s
        Some(true) if poll.elapsed() > Duration::from_secs(30) => Some("the script is silent"),
        // KWin being slow to answer is not a reason by itself
        None if poll.elapsed() > Duration::from_secs(45) => Some("the script is silent and KWin does not answer"),
        _ => None,
    }
}

/// what a package needs to declare to send a command; keyboard layouts and screens are free
fn needs(c: &Command) -> Option<&'static str> {
    match c {
        Command::Activate { .. } | Command::Close { .. } | Command::Minimize { .. } | Command::Restore { .. } | Command::Kill { .. } => Some("windows.control"),
        Command::SwitchDesktop { .. } | Command::MoveToDesktop { .. } => Some("windows.control"),
        Command::AppMenuTrigger { .. } => Some("windows.control"),
        Command::MousePause { .. } | Command::Expect { .. } => Some("windows.control"),
        // showing a hidden window is as serious as seeing who watches the screen
        Command::Hide { .. } => Some("privacy"),
        // the user's own commands are in the list, with whatever they wrote in them
        Command::Shortcuts => Some("shortcuts.read"),
        Command::HideNotifications { .. } => Some(kvarts_ipc::grants::NOT_FOR_SLOTS),
        Command::Icon { .. } | Command::Thumbs { .. } | Command::AppMenuRefresh | Command::AppMenuExpand { .. } => Some("windows.read"),
        _ => None,
    }
}

/// without "windows.read" a slot learns nothing about the windows; layouts and shortcuts still arrive
fn seen(e: Event, may: &dyn Fn(&str) -> bool) -> Option<Event> {
    // the answer goes to everyone who listens, not only to the one who asked
    if matches!(e, Event::Shortcuts { .. }) {
        return may("shortcuts.read").then_some(e);
    }
    if may("windows.read") {
        return Some(e);
    }
    match e {
        Event::Snapshot { current_layout, layouts, pointer, desktops, current_desktop, .. } => Some(Event::Snapshot {
            windows: Default::default(),
            active: String::new(),
            current_layout,
            layouts,
            pointer,
            expected: Vec::new(),
            desktops,
            current_desktop,
        }),
        Event::Expected { .. } | Event::Upsert { .. } | Event::Remove { .. } | Event::Active { .. } | Event::Thumb { .. } | Event::AppMenu { .. } | Event::AppMenuSub { .. } => None,
        e => Some(e),
    }
}

fn main() -> Result<()> {
    // end of the session (kvarts-wmd.service): borrowed shortcuts go back into Plasma's file
    if std::env::args().nth(1).as_deref() == Some("restore-keys") {
        return keys::restore();
    }
    // after the login (kvarts-reopen.service): the programs that were open at the end of the last session
    if std::env::args().nth(1).as_deref() == Some("reopen") {
        return reopen::reopen();
    }
    run()
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn run() -> Result<()> {
    kvarts_ipc::ensure_free("wm")?;
    let (events, _) = broadcast::channel(256);
    let (cmd_tx, cmd_rx) = mpsc::channel(64);
    let sh = Arc::new(Shared { state: StdMutex::default(), events, cmd_tx, lamp: Default::default(), poll: StdMutex::new(std::time::Instant::now()) });

    let conn = zbus::connection::Builder::session()?
        .name("org.kvarts.Wm")?
        .serve_at("/org/kvarts/Wm", WmService { sh: sh.clone(), cmd_rx: Mutex::new(cmd_rx) })?
        .build()
        .await
        .context("another kvarts-wmd already running?")?;


    // (re)load the KWin script now and whenever KWin restarts
    let c2 = conn.clone();
    kvarts_ipc::alive::essential("KWin script", async move {
        use futures_util::StreamExt;
        let dbus = zbus::fdo::DBusProxy::new(&c2).await.unwrap();
        // Only KWin's name, filtered by the bus. Nothing reads this stream until the script is loaded, and a full
        // queue (64) stops zbus from reading the socket at all: with every client's signal in it, the programs a
        // login starts filled it, and each reply KWin sent was never seen (a taskbar without windows for 35 s).
        let mut owner = dbus.receive_name_owner_changed_with_args(&[(0, "org.kde.KWin")]).await.unwrap();
        // KWin may not be up yet at session start. Do not call it before it owns its bus name: the call
        // fails with ServiceUnknown, and the connection then sits on the next replies for tens of seconds.
        for _ in 0..300 {
            if dbus.name_has_owner("org.kde.KWin".try_into().unwrap()).await.unwrap_or(false) { break }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        // which KWin the script went to: its own start is still waiting in `owner`, and must not load it again
        let mut served = None;
        for n in 0..60 {
            served = dbus.get_name_owner("org.kde.KWin".try_into().unwrap()).await.ok().map(|o| o.to_string());
            match load_script(&c2).await {
                Ok(()) => break,
                Err(e) => {
                    eprintln!("kvarts-wmd: {e:#} (retrying)");
                    if n == 4 { eprintln!("kvarts-wmd: restarting"); std::process::exit(1); }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
        while let Some(s) = owner.next().await {
            if let Ok(a) = s.args() {
                let new = a.new_owner().as_ref().map(|o| o.to_string());
                if a.name().as_str() == "org.kde.KWin" && new.is_some() && new != served {
                    served = new;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    if let Err(e) = load_script(&c2).await { eprintln!("kvarts-wmd: {e:#}"); }
                }
            }
        }
    });

    // watchdog: when the script is gone or dead, bring it back; a command it does not react to is checked at once
    let c3 = conn.clone();
    let wd_sh = sh.clone();
    kvarts_ipc::alive::essential("KWin script watchdog", async move {
        tokio::time::sleep(Duration::from_secs(8)).await;
        let mut fails = 0;
        loop {
            let clicked = tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(10)) => None,
                _ = CLICK.notified() => *CLICKED.lock().unwrap(),
            };
            if let Some(at) = clicked {
                tokio::time::sleep(ANSWER).await;
                if *wd_sh.poll.lock().unwrap() > at { continue }
            }
            let Ok(sc) = ScriptingProxy::new(&c3).await else { continue };
            let loaded = tokio::time::timeout(Duration::from_secs(4), sc.is_script_loaded(SCRIPT)).await;
            let poll = *wd_sh.poll.lock().unwrap();
            if let Some(why) = script_fault(loaded.ok().and_then(|l| l.ok()), poll, clicked) {
                eprintln!("kvarts-wmd: {why}, reloading the KWin script");
                *wd_sh.poll.lock().unwrap() = std::time::Instant::now();
                match load_script(&c3).await {
                    Ok(()) => fails = 0,
                    Err(e) => {
                        eprintln!("kvarts-wmd: {e:#}");
                        fails += 1;
                        // a wedged bus connection never recovers by retrying: restart (systemd brings us back)
                        if fails >= 3 { eprintln!("kvarts-wmd: giving up this connection, restarting"); std::process::exit(1); }
                    }
                }
            }
        }
    });

    let snap_sh = sh.clone();
    let coming = reopen::expected(&conn).await;
    let snapshot: kvarts_ipc::Snapshot<Event> = Arc::new(move || {
        let st = snap_sh.state.lock().unwrap();
        if kvarts_ipc::alive::probing() {
            return Event::Snapshot { windows: Vec::new(), active: String::new(), current_layout: 0, layouts: Vec::new(), pointer: String::new(), expected: Vec::new(), desktops: Vec::new(), current_desktop: String::new() };
        }
        st.snapshot()
    });
    let tx = sh.cmd_tx.clone();
    let wm = sh.clone();
    keys::start(sh.clone());
    appicon::watch(sh.clone());
    appmenu::spawn(conn.clone());
    let lamp = lamp::start(sh.clone(), tokio::runtime::Handle::current());
    if let Some(l) = &lamp { let _ = sh.lamp.set(l.clone()); }
    let light = brightness::start(sh.events.clone());
    let thumbs = thumbs::start(conn.clone(), sh.events.clone());
    privacy::spawn();
    portal::spawn(sh.clone());
    cast::spawn();
    reopen::remember(sh.clone(), conn.clone());
    sh.state.lock().unwrap().expected = coming;
    let done = sh.clone();
    tokio::spawn(async move {
        // whatever happened to the programs, nothing is waited for any longer
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let e = done.state.lock().unwrap().expect_none();
        if let Some(e) = e { let _ = done.events.send(e); }
    });
    snow::start(conn.clone());
    glass::start(conn.clone());
    hide::start(sh.clone());
    let kb = keyboard::start(conn.clone(), sh.clone());
    let bus = conn.clone();
    let on_cmd: kvarts_ipc::OnCommand<Command> = Arc::new(move |c| {
        match &c {
            Command::NextLayout => { kb.next(); return }
            Command::Expect { places } if places.is_empty() => {
                let e = wm.state.lock().unwrap().expect_none();
                if let Some(e) = e { let _ = wm.events.send(e); }
                return
            }
            Command::SetLayout { index } => { kb.set(*index); return }
            Command::Kill { ids } => { kill(&wm, ids); return }
            Command::Outputs => { outputs::send_outputs(wm.events.clone()); return }
            Command::ConfigureOutputs { outputs } => { outputs::configure(wm.events.clone(), outputs.clone()); return }
            Command::TryOutputs { outputs, seconds } => { outputs::try_out(wm.events.clone(), outputs.clone(), *seconds); return }
            Command::KeepOutputs { keep } => { outputs::keep(wm.events.clone(), *keep); return }
            Command::Brightness => { let _ = light.send(brightness::Request::Read); return }
            Command::SetBrightness { id, percent } => { let _ = light.send(brightness::Request::Set(id.clone(), *percent)); return }
            Command::Shortcuts => { keys::send_list(wm.events.clone()); return }
            Command::MousePause { on } => { keys::mouse_pause(wm.events.clone(), *on); return }
            Command::PickColor => { pick::color(bus.clone(), wm.events.clone()); return }
            Command::AppMenuRefresh => { appmenu::refresh(bus.clone(), wm.clone()); return }
            Command::AppMenuExpand { window, id } => { appmenu::expand(bus.clone(), wm.clone(), window.clone(), *id); return }
            Command::AppMenuTrigger { window, id } => { appmenu::trigger(bus.clone(), wm.clone(), window.clone(), *id); return }
            _ => {}
        }
        if let Command::Icon { ids, output, x, y, w, h } = c {
            if let Some(l) = &lamp {
                // ids come from a socket client: only windows we know
                let ids: Vec<String> = { let st = wm.state.lock().unwrap(); ids.into_iter().filter(|id| st.windows.iter().any(|w| &w.id == id)).collect() };
                if ids.is_empty() { return }
                let _ = l.send(lamp::Msg::Icon(lamp::Icon { ids, output, rect: (x.max(0) as u32, y.max(0) as u32, w.max(1) as u32, h.max(1) as u32) }));
            }
            return;
        }
        if let Command::Thumbs { ids } = c {
            // ids come from a socket client and end up in file names: only windows we know
            let st = wm.state.lock().unwrap();
            let _ = thumbs.send(ids.into_iter().filter(|id| st.windows.iter().any(|w| &w.id == id && w.hidden.is_empty())).collect());
            return;
        }
        if let Command::Hide { ids, on: true, look: Some(look) } = c {
            hide::hide_as(wm.clone(), ids, look);
            return;
        }
        // bounded: while the script is not polling, the excess is dropped instead of piling up
        *CLICKED.lock().unwrap() = Some(std::time::Instant::now());
        if tx.try_send(serde_json::to_string(&c).unwrap().into()).is_err() { eprintln!("kvarts-wmd: command queue full, dropped"); }
        CLICK.notify_one();
    });
    tokio::select! {
        r = menu::serve(sh.clone()) => r?,
        r = kvarts_ipc::serve_guarded("wm", sh.events.clone(), snapshot, on_cmd, kvarts_ipc::Guard { command: needs, event: seen }) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // RELOAD is a process-wide Notify: tests that poll or reload must not overlap
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn serial() -> std::sync::MutexGuard<'static, ()> { SERIAL.lock().unwrap_or_else(|e| e.into_inner()) }

    fn win(id: &str) -> Window { Window { id: id.into(), title: format!("t{id}"), app: "app".into(), pid: 100, ..Default::default() } }
    fn svc() -> (WmService, broadcast::Receiver<Event>, Arc<Shared>) {
        let (events, rx) = broadcast::channel(64);
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let sh = Arc::new(Shared { state: StdMutex::default(), events, cmd_tx, lamp: Default::default(), poll: StdMutex::new(std::time::Instant::now()) });
        (WmService { sh: sh.clone(), cmd_rx: Mutex::new(cmd_rx) }, rx, sh)
    }
    fn json(w: &Window) -> String { serde_json::to_string(w).unwrap() }

    #[test]
    fn snapshot_json_shape() {
        let st = State { gone: Default::default(), expected: vec![], desktops: vec![], current_desktop: String::new(), windows: vec![win("a")], active: "a".into(), layout: 1, layouts: vec![Layout { short: "ru".into(), ..Default::default() }], pointer: "DP-1".into() };
        let v = serde_json::to_value(st.snapshot()).unwrap();
        assert_eq!(v["type"], "snapshot");
        assert_eq!(v["active"], "a");
        assert_eq!(v["current_layout"], 1);
        assert_eq!(v["pointer"], "DP-1");
        assert_eq!(v["windows"][0]["id"], "a");
        assert_eq!(v["layouts"][0]["short"], "ru");
    }

    #[test]
    fn empty_snapshot_is_valid() {
        let v = serde_json::to_value(State::default().snapshot()).unwrap();
        assert_eq!(v["windows"].as_array().unwrap().len(), 0);
        assert_eq!(v["active"], "");
        assert_eq!(v["current_layout"], 0);
    }

    #[test]
    fn snapshot_roundtrips_and_tolerates_missing_optional_fields() {
        let e: Event = serde_json::from_str(r#"{"type":"snapshot","windows":[],"active":"x"}"#).unwrap();
        match e { Event::Snapshot { active, current_layout, layouts, pointer, .. } => {
            assert_eq!((active.as_str(), current_layout, layouts.len(), pointer.as_str()), ("x", 0, 0, ""));
        } _ => panic!() }
    }

    #[test]
    fn needs_permissions() {
        let id = || "x".to_string();
        for c in [Command::Activate { id: id() }, Command::Close { id: id() }, Command::Minimize { id: id() }, Command::Restore { id: id() }, Command::Kill { ids: vec![] }] {
            assert_eq!(needs(&c), Some("windows.control"));
        }
        for c in [Command::Icon { ids: vec![], output: "".into(), x: 0, y: 0, w: 1, h: 1 }, Command::Thumbs { ids: vec![] }] {
            assert_eq!(needs(&c), Some("windows.read"));
        }
        for c in [Command::NextLayout, Command::SetLayout { index: 1 }, Command::Outputs, Command::Brightness] {
            assert_eq!(needs(&c), None);
        }
    }

    #[test]
    fn seen_passes_everything_with_read_permission() {
        let all = |_: &str| true;
        assert!(matches!(seen(Event::Remove { id: "a".into() }, &all), Some(Event::Remove { .. })));
        assert!(matches!(seen(Event::Active { id: "a".into() }, &all), Some(Event::Active { .. })));
        let e = Event::Snapshot { windows: vec![win("a")], active: "a".into(), current_layout: 0, layouts: vec![], pointer: String::new(), expected: vec![], desktops: vec![], current_desktop: String::new() };
        match seen(e, &all) { Some(Event::Snapshot { windows, active, .. }) => assert_eq!((windows.len(), active.as_str()), (1, "a")), _ => panic!() }
    }

    #[test]
    fn an_expected_window_leaves_the_list_when_it_is_in_its_place() {
        let place = Place { app: "a".into(), output: "DP-1".into(), w: 100, h: 50, ..Default::default() };
        let mut st = State { expected: vec![place.clone(), Place { app: "b".into(), ..place }], ..Default::default() };
        let mut w = Window { app: "a".into(), output: "DP-1".into(), w: 30, h: 30, ..win("a") };
        assert!(st.arrived(&w).is_none(), "a splash window is not it");
        (w.w, w.h) = (100, 50);
        assert!(matches!(st.arrived(&w), Some(Event::Expected { places }) if places.len() == 1));
        assert!(st.arrived(&w).is_none());
        assert!(st.expect_none().is_some() && st.expect_none().is_none());
    }

    #[test]
    fn seen_hides_windows_without_read_permission() {
        let none = |_: &str| false;
        let e = Event::Snapshot { windows: vec![win("a")], active: "a".into(), current_layout: 2, layouts: vec![Layout::default()], pointer: "DP-2".into(), expected: vec![Place::default()], desktops: vec![], current_desktop: "d1".into() };
        match seen(e, &none) {
            Some(Event::Snapshot { windows, active, current_layout, layouts, pointer, expected, current_desktop, .. }) => {
                assert!(windows.is_empty() && expected.is_empty());
                assert_eq!(active, "");
                assert_eq!((current_layout, layouts.len(), pointer.as_str(), current_desktop.as_str()), (2, 1, "DP-2", "d1"));
            }
            _ => panic!(),
        }
        assert!(seen(Event::Upsert { window: win("a") }, &none).is_none());
        assert!(seen(Event::Remove { id: "a".into() }, &none).is_none());
        assert!(seen(Event::Active { id: "a".into() }, &none).is_none());
        assert!(seen(Event::Thumb { id: "a".into(), path: "/p".into() }, &none).is_none());
        assert!(seen(Event::AppMenu { window: "a".into(), items: vec![] }, &none).is_none());
        assert!(seen(Event::AppMenuSub { window: "a".into(), parent: 1, items: vec![] }, &none).is_none());
        assert!(matches!(seen(Event::Pointer { output: "x".into() }, &none), Some(Event::Pointer { .. })));
        assert!(matches!(seen(Event::Shortcut { name: "n".into(), output: "".into() }, &none), Some(Event::Shortcut { .. })));
        assert!(matches!(seen(Event::Layouts { current: 0, layouts: vec![] }, &none), Some(Event::Layouts { .. })));
        assert!(matches!(seen(Event::Desktops { desktops: vec![], current: "d1".into() }, &none), Some(Event::Desktops { .. })));
        assert!(matches!(seen(Event::Outputs { outputs: vec![] }, &none), Some(Event::Outputs { .. })));
    }

    #[test]
    fn seen_checks_the_right_permission_name() {
        let only_read = |p: &str| p == "windows.read";
        assert!(seen(Event::Remove { id: "a".into() }, &only_read).is_some());
        let only_control = |p: &str| p == "windows.control";
        assert!(seen(Event::Remove { id: "a".into() }, &only_control).is_none());
    }

    #[tokio::test]
    async fn reset_replaces_state_and_broadcasts_snapshot() {
        let (s, mut rx, sh) = svc();
        s.reset(serde_json::to_string(&vec![win("a"), win("b")]).unwrap(), "b".into()).await;
        let st = sh.state.lock().unwrap();
        assert_eq!((st.windows.len(), st.active.as_str()), (2, "b"));
        match rx.try_recv().unwrap() { Event::Snapshot { windows, active, .. } => assert_eq!((windows.len(), active.as_str()), (2, "b")), _ => panic!() }
    }

    #[tokio::test]
    async fn reset_with_garbage_json_clears_windows() {
        let (s, mut rx, sh) = svc();
        s.reset(serde_json::to_string(&vec![win("a")]).unwrap(), "a".into()).await;
        let _ = rx.try_recv();
        s.reset("not json".into(), "".into()).await;
        assert!(sh.state.lock().unwrap().windows.is_empty());
        assert!(matches!(rx.try_recv().unwrap(), Event::Snapshot { .. }));
    }

    #[tokio::test]
    async fn reset_keeps_layout_and_pointer() {
        let (s, _rx, sh) = svc();
        { let mut st = sh.state.lock().unwrap(); st.layout = 3; st.pointer = "DP-1".into(); }
        s.reset("[]".into(), "".into()).await;
        let st = sh.state.lock().unwrap();
        assert_eq!((st.layout, st.pointer.as_str()), (3, "DP-1"));
    }

    #[tokio::test]
    async fn upsert_adds_then_updates_then_ignores_identical() {
        let (s, mut rx, sh) = svc();
        s.upsert(json(&win("a"))).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Upsert { .. }));
        let mut w = win("a");
        w.title = "new".into();
        s.upsert(json(&w)).await;
        match rx.try_recv().unwrap() { Event::Upsert { window } => assert_eq!(window.title, "new"), _ => panic!() }
        assert_eq!(sh.state.lock().unwrap().windows.len(), 1);
        // identical: no event
        s.upsert(json(&w)).await;
        assert!(rx.try_recv().is_err());
        assert_eq!(sh.state.lock().unwrap().windows[0].title, "new");
    }

    #[tokio::test]
    async fn upsert_ignores_invalid_json() {
        let (s, mut rx, sh) = svc();
        s.upsert("{".into()).await;
        s.upsert("".into()).await;
        s.upsert(r#"{"id": 5}"#.into()).await;
        assert!(sh.state.lock().unwrap().windows.is_empty());
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn upsert_accepts_partial_window_with_defaults() {
        let (s, _rx, sh) = svc();
        s.upsert(r#"{"id":"z","title":"T"}"#.into()).await;
        let st = sh.state.lock().unwrap();
        assert_eq!(st.windows[0].id, "z");
        assert!(!st.windows[0].minimized);
        assert_eq!(st.windows[0].pid, 0);
    }

    #[tokio::test]
    async fn upsert_keeps_order_of_existing_windows() {
        let (s, _rx, sh) = svc();
        for id in ["a", "b", "c"] { s.upsert(json(&win(id))).await; }
        let mut b = win("b");
        b.minimized = true;
        s.upsert(json(&b)).await;
        let st = sh.state.lock().unwrap();
        let ids: Vec<_> = st.windows.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert!(st.windows[1].minimized);
    }

    #[tokio::test]
    async fn remove_deletes_and_always_broadcasts() {
        let (s, mut rx, sh) = svc();
        s.upsert(json(&win("a"))).await;
        s.upsert(json(&win("b"))).await;
        let _ = rx.try_recv(); let _ = rx.try_recv();
        s.remove("a".into()).await;
        assert_eq!(sh.state.lock().unwrap().windows.len(), 1);
        assert!(matches!(rx.try_recv().unwrap(), Event::Remove { id } if id == "a"));
        // unknown id still announces
        s.remove("nope".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Remove { id } if id == "nope"));
        assert_eq!(sh.state.lock().unwrap().windows.len(), 1);
    }

    #[tokio::test]
    async fn late_upsert_does_not_bring_back_a_removed_window() {
        let (s, mut rx, sh) = svc();
        s.upsert(json(&win("a"))).await;
        s.remove("a".into()).await;
        let _ = rx.try_recv(); let _ = rx.try_recv();
        s.upsert(json(&win("a"))).await;
        assert!(sh.state.lock().unwrap().windows.is_empty());
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn remove_informs_lamp_worker() {
        let (s, _rx, sh) = svc();
        let (tx, rx) = lamp::pair().unwrap();
        sh.lamp.set(tx).unwrap();
        s.remove("w1".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), lamp::Msg::Remove(id) if id == "w1"));
    }

    #[tokio::test]
    async fn active_only_announces_changes() {
        let (s, mut rx, sh) = svc();
        s.active("a".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Active { id } if id == "a"));
        s.active("a".into()).await;
        assert!(rx.try_recv().is_err());
        s.active("".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Active { id } if id.is_empty()));
        assert_eq!(sh.state.lock().unwrap().active, "");
    }

    #[tokio::test]
    async fn pointer_only_announces_changes() {
        let (s, mut rx, sh) = svc();
        s.pointer("DP-1".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Pointer { output } if output == "DP-1"));
        s.pointer("DP-1".into()).await;
        assert!(rx.try_recv().is_err());
        s.pointer("HDMI-1".into()).await;
        assert!(matches!(rx.try_recv().unwrap(), Event::Pointer { .. }));
        assert_eq!(sh.state.lock().unwrap().pointer, "HDMI-1");
    }

    #[tokio::test]
    async fn pointer_shows_up_in_new_snapshot() {
        let (s, _rx, sh) = svc();
        s.pointer("DP-3".into()).await;
        match sh.state.lock().unwrap().snapshot() { Event::Snapshot { pointer, .. } => assert_eq!(pointer, "DP-3"), _ => panic!() }
    }

    #[tokio::test]
    async fn shortcut_is_forwarded_without_state_change() {
        let (s, mut rx, sh) = svc();
        s.shortcut("launcher".into(), "DP-1".into()).await;
        match rx.try_recv().unwrap() { Event::Shortcut { name, output } => assert_eq!((name.as_str(), output.as_str()), ("launcher", "DP-1")), _ => panic!() }
        assert!(sh.state.lock().unwrap().windows.is_empty());
    }

    #[tokio::test]
    async fn events_without_listeners_do_not_panic() {
        let (s, rx, _sh) = svc();
        drop(rx);
        s.active("a".into()).await;
        s.remove("a".into()).await;
        s.upsert(json(&win("a"))).await;
        s.shortcut("a".into(), "".into()).await;
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_returns_queued_command_at_once() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        sh.cmd_tx.send("one".to_string().into()).await.unwrap();
        sh.cmd_tx.send("two".to_string().into()).await.unwrap();
        assert_eq!(s.next_command().await, "one");
        assert_eq!(s.next_command().await, "two");
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_keepalive_after_20s() {
        let _g = serial();
        let (s, _rx, _sh) = svc();
        let t = tokio::time::Instant::now();
        assert_eq!(s.next_command().await, "");
        let e = t.elapsed();
        assert!(e >= Duration::from_secs(20) && e < Duration::from_secs(21), "{e:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_stays_under_dbus_timeout() {
        let _g = serial();
        let (s, _rx, _sh) = svc();
        let t = tokio::time::Instant::now();
        let _ = s.next_command().await;
        assert!(t.elapsed() < Duration::from_secs(25));
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_wakes_on_late_command() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        let tx = sh.cmd_tx.clone();
        tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(5)).await; tx.send("late".to_string().into()).await.unwrap(); });
        let t = tokio::time::Instant::now();
        assert_eq!(s.next_command().await, "late");
        assert!(t.elapsed() < Duration::from_secs(6));
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_with_closed_queue_returns_empty() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        // the Shared keeps a sender; replace by dropping every sender we can reach is not possible,
        // so close the receiver side by taking it out of the service
        s.cmd_rx.lock().await.close();
        assert_eq!(s.next_command().await, "");
        drop(sh);
    }

    #[tokio::test(start_paused = true)]
    async fn a_command_that_waited_too_long_is_forgotten() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        sh.cmd_tx.send("old".to_string().into()).await.unwrap();
        tokio::time::sleep(STALE + Duration::from_secs(1)).await;
        sh.cmd_tx.send("new".to_string().into()).await.unwrap();
        assert_eq!(s.next_command().await, "new");
    }

    #[test]
    fn a_dead_script_is_told_from_a_working_one() {
        let now = std::time::Instant::now();
        let ago = |s| now - Duration::from_secs(s);
        assert!(script_fault(Some(true), ago(19), None).is_none());
        assert!(script_fault(Some(false), ago(0), None).is_some());
        assert!(script_fault(Some(true), ago(31), None).is_some());
        // a command: the next poll came after it, or never did
        assert!(script_fault(Some(true), ago(1), Some(ago(2))).is_none());
        assert!(script_fault(Some(true), ago(5), Some(ago(2))).is_some());
        // KWin is busy: wait for it
        assert!(script_fault(None, ago(5), Some(ago(2))).is_none());
        assert!(script_fault(None, ago(46), None).is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn next_command_updates_poll_timestamp() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        let old = std::time::Instant::now() - Duration::from_secs(100);
        *sh.poll.lock().unwrap() = old;
        sh.cmd_tx.send("x".to_string().into()).await.unwrap();
        s.next_command().await;
        assert!(*sh.poll.lock().unwrap() > old);
    }

    #[tokio::test(start_paused = true)]
    async fn reload_releases_waiting_poll_without_swallowing_command() {
        let _g = serial();
        let (s, _rx, sh) = svc();
        let s = Arc::new(s);
        let s2 = s.clone();
        let h = tokio::spawn(async move { s2.next_command().await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        RELOAD.notify_waiters();
        assert_eq!(h.await.unwrap(), "");
        // the command queued afterwards goes to the next poll
        sh.cmd_tx.send("fresh".to_string().into()).await.unwrap();
        assert_eq!(s.next_command().await, "fresh");
    }

    #[tokio::test(start_paused = true)]
    async fn second_poll_gets_released_by_reload_while_first_holds_lock() {
        let _g = serial();
        let (s, _rx, _sh) = svc();
        let s = Arc::new(s);
        let (a, b) = (s.clone(), s.clone());
        let h1 = tokio::spawn(async move { a.next_command().await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        let h2 = tokio::spawn(async move { b.next_command().await });
        tokio::time::sleep(Duration::from_secs(1)).await;
        RELOAD.notify_waiters();
        assert_eq!(h1.await.unwrap(), "");
        assert_eq!(h2.await.unwrap(), "");
    }

    #[test]
    fn kill_ignores_unknown_ids_and_unsafe_pids() {
        // pid 0/1/self and ids we do not know must never be signalled; this test would kill the runner if broken
        let (_s, _rx, sh) = svc();
        {
            let mut st = sh.state.lock().unwrap();
            let mut a = win("a"); a.pid = 0;
            let mut b = win("b"); b.pid = 1;
            let mut c = win("c"); c.pid = std::process::id();
            let mut d = win("d"); d.pid = u32::MAX;
            st.windows = vec![a, b, c, d];
        }
        kill(&sh, &["a".into(), "b".into(), "c".into(), "d".into(), "unknown".into()]);
    }

    #[test]
    fn kill_signals_known_window_pid_only() {
        let (_s, _rx, sh) = svc();
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let mut bystander = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        {
            let mut st = sh.state.lock().unwrap();
            let mut a = win("a"); a.pid = child.id();
            let mut b = win("b"); b.pid = bystander.id();
            st.windows = vec![a, b];
        }
        kill(&sh, &["a".into(), "a".into(), "zzz".into()]);
        assert!(!child.wait().unwrap().success());
        assert!(bystander.try_wait().unwrap().is_none());
        bystander.kill().unwrap();
        bystander.wait().unwrap();
    }

    #[test]
    fn script_path_prefers_env_override() {
        // only reads the environment; other tests do not touch KVARTS_WM_SCRIPT
        unsafe { std::env::set_var("KVARTS_WM_SCRIPT", "/tmp/x/main.js") };
        assert_eq!(script_path(), PathBuf::from("/tmp/x/main.js"));
        unsafe { std::env::remove_var("KVARTS_WM_SCRIPT") };
    }
}
