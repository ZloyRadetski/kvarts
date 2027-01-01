//! Windows that were open when the session ended are opened again after the next login (`session.reopen`).
//!
//! `remember` runs in the daemon: it writes the list of windows a few seconds after it changed, so it survives a power
//! cut as well. `reopen` is a separate short run after the login: one program at a time, each when the one before has
//! its window and the processor is free.
//!
//! The list holds desktop file ids and places: no titles and no command lines (those can hold passwords). In a terminal
//! only the programs described in `restore/*.toml` are started again, never another command.
use crate::Shared;
use anyhow::{Context, Result};
use futures_util::StreamExt;
use kvarts_config::{i18n::tr, icons::DesktopIndex, Store};
use kvarts_proto::{Command, Event, Place, Window};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::Arc, time::Duration};
use tokio::time::{sleep, timeout, Instant};
use zbus::Connection;

/// written this long after the last change, so that dragging a window is one write
const SETTLE: Duration = Duration::from_secs(5);
/// what happens inside a terminal (another folder, another conversation) moves no window: looked at this often
const TERMINALS: Duration = Duration::from_secs(60);
/// the next program starts after this long even when the one before shows no window
const WINDOW: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// id of the desktop file
    desktop: String,
    /// comes back by itself, only its place is needed
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    autostart: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    terminal: Option<Tab>,
    #[serde(flatten)]
    place: Place,
}

/// a shell in a terminal
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Tab {
    dir: String,
    /// `[[program]]` that ran in it, and what it continues with
    #[serde(skip_serializing_if = "String::is_empty")]
    program: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    id: String,
}

// ---- restore/*.toml ------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Rules {
    terminal: Vec<Terminal>,
    program: Vec<Program>,
}
#[derive(Debug, Deserialize)]
struct Terminal {
    app: String,
    open: Vec<String>,
    #[serde(default)]
    run: Vec<String>,
}
#[derive(Debug, Deserialize)]
struct Program {
    name: String,
    session: String,
    id: String,
    resume: Vec<String>,
}

impl Rules {
    /// the user's own files first: the first rule for a program counts
    fn load() -> Rules {
        let mut dirs = vec![kvarts_config::store::config_dir().join("restore")];
        dirs.extend(std::env::var_os("KVARTS_RESTORE_PATH").map(PathBuf::from));
        dirs.extend(kvarts_config::desktop::data_dirs().into_iter().map(|d| d.join("kvarts/restore.d")));
        let mut all = Rules::default();
        for f in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten()).map(|e| e.path()) {
            if f.extension().is_none_or(|e| e != "toml") { continue }
            match std::fs::read_to_string(&f).map_err(anyhow::Error::from).and_then(|t| Ok(toml::from_str::<Rules>(&t)?)) {
                Ok(r) => { all.terminal.extend(r.terminal); all.program.extend(r.program); }
                Err(e) => eprintln!("kvarts-wmd: {}: {e:#}", f.display()),
            }
        }
        all
    }
    fn terminal(&self, app: &str) -> Option<&Terminal> { self.terminal.iter().find(|t| t.app == app) }
    fn program(&self, name: &str) -> Option<&Program> { self.program.iter().find(|p| p.name == name) }
}

/// goes into a shell command: letters, digits and a few signs, never an option
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn quote(s: &str) -> String { format!("'{}'", s.replace('\\', "\\\\").replace('\'', "'\\''")) }

/// the command that opens this tab again
fn terminal_command(t: &Terminal, tab: &Tab, program: Option<&Program>, shell: &str) -> Vec<String> {
    let fill = |s: &String, script: &str| match s.as_str() {
        "{shell}" => shell.to_string(),
        "{script}" => script.to_string(),
        s => s.replace("{dir}", &tab.dir),
    };
    let mut v: Vec<String> = t.open.iter().map(|s| fill(s, "")).collect();
    if let Some(p) = program.filter(|_| safe_id(&tab.id)) {
        let words: Vec<String> = p.resume.iter().map(|w| quote(&w.replace("{id}", &tab.id))).collect();
        let script = format!("{}; exec {}", words.join(" "), quote(shell));
        v.extend(t.run.iter().map(|s| fill(s, &script)));
    }
    v
}

// ---- /proc ---------------------------------------------------------------

/// parent, terminal, foreground process of that terminal
fn stat(pid: u32) -> Option<(u32, i32, i32)> { parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?) }
fn parse_stat(s: &str) -> Option<(u32, i32, i32)> {
    let f: Vec<&str> = s.rsplit_once(')')?.1.split_whitespace().collect();
    Some((f.get(1)?.parse().ok()?, f.get(4)?.parse().ok()?, f.get(5)?.parse().ok()?))
}

fn cwd(pid: u32) -> Option<String> {
    let d = std::fs::read_link(format!("/proc/{pid}/cwd")).ok()?;
    d.is_dir().then(|| d.to_str().map(str::to_string)).flatten()
}

/// the shells of a terminal, oldest first, as its windows are
fn tabs(terminal: u32, rules: &Rules) -> Vec<Tab> {
    let mut kids: Vec<u32> = std::fs::read_dir(format!("/proc/{terminal}/task")).into_iter().flatten().flatten()
        .filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok())
        .flat_map(|s| s.split_whitespace().filter_map(|p| p.parse().ok()).collect::<Vec<u32>>())
        .collect();
    kids.sort_unstable();
    kids.into_iter().filter_map(|pid| {
        let (_, tty, front) = stat(pid)?;
        if tty == 0 { return None }
        let mut tab = Tab { dir: cwd(pid)?, ..Default::default() };
        if let Some((p, id, dir)) = u32::try_from(front).ok().and_then(|f| running(f, rules)) {
            tab = Tab { dir: dir.unwrap_or(tab.dir), program: p, id };
        }
        Some(tab)
    }).collect()
}

/// the described program with this process, if it is one
fn running(pid: u32, rules: &Rules) -> Option<(String, String, Option<String>)> {
    rules.program.iter().find_map(|p| {
        let file = p.session.replace("{pid}", &pid.to_string());
        let file = match file.strip_prefix("~/") { Some(f) => crate::dirs_home().join(f), None => file.into() };
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
        let id = v.get(&p.id)?.as_str().filter(|i| safe_id(i))?;
        Some((p.name.clone(), id.to_string(), cwd(pid)))
    })
}

fn autostarted(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/cgroup")).is_ok_and(|c| c.trim_end().ends_with("@autostart.service"))
}

// ---- remembering ---------------------------------------------------------

pub fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| crate::dirs_home().join(".local/state"));
    base.join("kvarts")
}
fn file() -> PathBuf { state_dir().join("windows.json") }
/// there while programs are being opened: left behind, the last time ended badly
fn guard() -> PathBuf { file().with_file_name("windows-reopening") }

fn wanted(w: &Window) -> bool { !w.skip_taskbar && !w.game && !w.app.is_empty() && w.pid > 0 }

fn place(w: &Window) -> Place {
    Place { app: w.app.clone(), output: w.output.clone(), desktops: w.desktops.clone(), x: w.x, y: w.y, w: w.w, h: w.h, minimized: w.minimized, maximized: w.maximized }
}

/// Desktop ids of the programs seen so far: reading every desktop file for each write would cost more than the rest
#[derive(Default)]
struct Ids(HashMap<[String; 3], Option<String>>);
impl Ids {
    fn get(&mut self, w: &Window, index: &mut Option<DesktopIndex>) -> Option<String> {
        let key = [w.app.clone(), w.wm_class.clone(), w.wm_name.clone()];
        if let Some(id) = self.0.get(&key) { return id.clone() }
        let index = index.get_or_insert_with(DesktopIndex::load);
        let id = key.iter().filter(|s| !s.is_empty()).find_map(|s| index.lookup(s)).map(|d| d.id.clone());
        self.0.insert(key, id.clone());
        id
    }
}

/// what is remembered of these windows. `skip`: desktop ids the user never wants back
fn collect(windows: &[Window], ids: &mut Ids, rules: &Rules, skip: &[String]) -> Vec<Saved> {
    let mut out: Vec<Saved> = Vec::new();
    let mut done = HashSet::new();
    let mut index = None;
    for w in windows.iter().filter(|w| wanted(w)) {
        let Some(id) = ids.get(w, &mut index) else { continue };
        if skip.contains(&id) { continue }
        let one = Saved { desktop: id, autostart: autostarted(w.pid), terminal: None, place: place(w) };
        if rules.terminal(&w.app).is_none() { out.push(one); continue }
        // Which tab is in which window cannot be asked: the first to the first, those left over get a window each
        if !done.insert(w.pid) { continue }
        let places: Vec<&Window> = windows.iter().filter(|x| x.pid == w.pid && wanted(x)).collect();
        for (i, t) in tabs(w.pid, rules).into_iter().enumerate() {
            out.push(Saved { terminal: Some(t), place: place(places[i.min(places.len() - 1)]), ..one.clone() });
        }
    }
    out
}

/// Ends of the session look like the user closing everything. The list is left alone from their first moment, and
/// until kvarts-reopen.service has read it after a login.
async fn may_write(conn: &Connection) -> bool {
    if std::env::var_os("KVARTS_NO_APPLY").is_some() { return true }   // a test session has no systemd of its own
    async fn check(conn: &Connection) -> Result<bool> {
        const SD: &str = "org.freedesktop.systemd1";
        let state: String = get(conn, SD, "/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager", "SystemState").await?;
        if state == "stopping" { return Ok(false) }
        for unit in ["kvarts-session.target", "kvarts-reopen.service"] {
            let path: zbus::zvariant::OwnedObjectPath = conn.call_method(Some(SD), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "LoadUnit", &unit).await?.body().deserialize()?;
            let active: String = get(conn, SD, path.as_str(), "org.freedesktop.systemd1.Unit", "ActiveState").await?;
            let (job, _): (u32, zbus::zvariant::OwnedObjectPath) = get(conn, SD, path.as_str(), "org.freedesktop.systemd1.Unit", "Job").await?;
            if active != "active" || job != 0 { return Ok(false) }
        }
        let system = Connection::system().await?;
        let off: bool = get(&system, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "PreparingForShutdown").await?;
        Ok(!off)
    }
    matches!(timeout(Duration::from_secs(5), check(conn)).await, Ok(Ok(true)))
}

async fn get<T>(conn: &Connection, dest: &str, path: &str, iface: &str, name: &str) -> Result<T>
where T: TryFrom<zbus::zvariant::OwnedValue>, T::Error: std::error::Error + Send + Sync + 'static {
    let r = conn.call_method(Some(dest), path, Some("org.freedesktop.DBus.Properties"), "Get", &(iface, name)).await?;
    Ok(T::try_from(r.body().deserialize::<zbus::zvariant::OwnedValue>()?)?)
}

fn mode(s: &Store) -> String { s.get_str("session.reopen", "always") }
fn skipped(s: &Store) -> Vec<String> {
    s.get("session.reopen_skip").and_then(|v| serde_json::from_value::<Vec<String>>(v).ok()).unwrap_or_default().into_iter().map(|a| a.trim_end_matches(".desktop").to_string()).collect()
}

/// whether `session.reopen` is enabled; fed from `config.sock` so `remember()` does not wake every 60 s when "off"
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub fn feed(values: &serde_json::Value) {
    let on = values.pointer("/session/reopen").and_then(|v| v.as_str()).unwrap_or("always") != "off";
    let prev = ENABLED.swap(on, std::sync::atomic::Ordering::Relaxed);
    if !on {
        let _ = std::fs::remove_file(file());
    } else if !prev {
        WAKE.notify_one();
    }
}

pub fn remember(sh: Arc<Shared>, conn: Connection) {
    let mut events = sh.events.subscribe();
    tokio::spawn(async move {
        use std::sync::atomic::Ordering;
        use tokio::sync::broadcast::error::RecvError;
        let (mut seen, mut last) = (Vec::<Place>::new(), None::<String>);
        let mut due = Instant::now() + TERMINALS;
        let mut ids = Ids::default();
        loop {
            if !ENABLED.load(Ordering::Relaxed) {
                last = None;
                // drain broadcasts passively or wait until configd enables session.reopen
                WAKE.notified().await;
                seen.clear();
                due = Instant::now() + SETTLE;
                continue;
            }
            match tokio::time::timeout_at(due, events.recv()).await {
                Ok(Err(RecvError::Closed)) => return,
                Ok(Ok(Event::Upsert { .. } | Event::Remove { .. } | Event::Snapshot { .. }) | Err(RecvError::Lagged(_))) => {
                    // titles change all the time, places do not
                    let now: Vec<Place> = sh.state.lock().unwrap().windows.iter().filter(|w| wanted(w)).map(place).collect();
                    if now != seen {
                        // a program that had no desktop file may have one now
                        if now.len() != seen.len() { ids.0.retain(|_, id| id.is_some()); }
                        seen = now;
                        due = Instant::now() + SETTLE;
                    }
                    continue;
                }
                Ok(Ok(_)) => continue,
                Err(_) => {}
            }
            if !ENABLED.load(Ordering::Relaxed) { continue; }
            due = Instant::now() + TERMINALS;
            let windows = sh.state.lock().unwrap().windows.clone();
            let mut known = std::mem::take(&mut ids);
            let done = tokio::task::spawn_blocking(move || {
                let store = Store::load();
                if mode(&store) == "off" { let _ = std::fs::remove_file(file()); return (known, None) }
                let list = collect(&windows, &mut known, &Rules::load(), &skipped(&store));
                (known, serde_json::to_string(&list).ok())
            }).await;
            let Ok((known, text)) = done else { continue };
            ids = known;
            let Some(text) = text else { last = None; continue };
            if last.as_ref() == Some(&text) || !may_write(&conn).await { continue }
            match kvarts_config::store::write_atomic(&file(), &text) {
                Ok(()) => last = Some(text),
                Err(e) => eprintln!("kvarts-wmd: windows are not remembered: {e:#}"),
            }
        }
    });
}

// ---- opening again -------------------------------------------------------

/// one start: what to run and where its windows go
#[derive(Debug, PartialEq)]
struct Start { app: String, command: Vec<String>, places: Vec<Place> }

/// what to open, what the user sees first; `open` = programs that have a window already
fn plan(saved: &[Saved], open: &HashSet<String>, rules: &Rules, shell: &str) -> Vec<Start> {
    let mut out: Vec<Start> = Vec::new();
    let mut resumed = HashSet::new();
    for s in saved.iter().filter(|s| !s.autostart && !open.contains(&s.place.app) && !s.desktop.starts_with('-')) {
        let app = s.place.app.clone();
        if let Some((tab, t)) = s.terminal.as_ref().zip(rules.terminal(&app)) {
            // one conversation in one window only
            let program = rules.program(&tab.program).filter(|_| resumed.insert(tab.id.clone()));
            let tab = Tab { dir: if std::path::Path::new(&tab.dir).is_dir() { tab.dir.clone() } else { crate::dirs_home().display().to_string() }, ..tab.clone() };
            out.push(Start { app, command: terminal_command(t, &tab, program, shell), places: vec![s.place.clone()] });
        } else if let Some(x) = out.iter_mut().find(|x| x.app == app) {
            x.places.push(s.place.clone());   // the program opens its other windows itself
        } else {
            out.push(Start { app, command: vec!["gtk-launch".into(), s.desktop.clone()], places: vec![s.place.clone()] });
        }
    }
    out.sort_by_key(|s| s.places.iter().all(|p| p.minimized));
    out
}

/// Where windows will come up in a moment, for parts that take their shape from them (the panel stretches under a
/// maximised one). Empty unless a login is under way and the windows come back without a question.
pub async fn expected(conn: &Connection) -> Vec<Place> {
    let store = Store::load();
    if mode(&store) != "always" || guard().exists() { return Vec::new() }
    if std::env::var_os("KVARTS_NO_APPLY").is_none() {
        const SD: &str = "org.freedesktop.systemd1";
        let state = async {
            let path: zbus::zvariant::OwnedObjectPath = conn.call_method(Some(SD), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "LoadUnit", &"kvarts-reopen.service").await?.body().deserialize()?;
            get::<String>(conn, SD, path.as_str(), "org.freedesktop.systemd1.Unit", "ActiveState").await
        };
        // "active" = they are back already, this is only a restart of the service
        if !matches!(timeout(Duration::from_secs(1), state).await, Ok(Ok(s)) if s == "inactive") { return Vec::new() }
    }
    let saved: Vec<Saved> = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let skip = skipped(&store);
    saved.into_iter().filter(|s| !skip.contains(&s.desktop)).map(|s| s.place).collect()
}

pub fn reopen() -> Result<()> {
    let store = Store::load();
    let mode = mode(&store);
    if mode == "off" { return Ok(()) }
    let Ok(text) = std::fs::read_to_string(file()) else { return Ok(()) };
    let saved: Vec<Saved> = serde_json::from_str(&text).context("windows.json")?;
    let skip = skipped(&store);
    let saved: Vec<Saved> = saved.into_iter().filter(|s| !skip.contains(&s.desktop)).collect();
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(open_all(saved, mode == "ask" || guard().exists()))
}

fn send(c: Command) { let _ = kvarts_ipc::blocking::call::<_, Event, ()>("wm", &c, Duration::from_millis(300), |_| Some(())); }

fn windows() -> Vec<Window> {
    match kvarts_ipc::blocking::snapshot::<Event>("wm", Duration::from_secs(2)) { Some(Event::Snapshot { windows, .. }) => windows, _ => Vec::new() }
}

async fn open_all(saved: Vec<Saved>, ask: bool) -> Result<()> {
    let rules = Rules::load();
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/sh".into());
    let conn = Connection::session().await?;
    let mut note = Note::new(&conn).await?;
    // these start by themselves in a moment
    let places: Vec<Place> = saved.iter().filter(|s| s.autostart).map(|s| s.place.clone()).collect();
    if !places.is_empty() { send(Command::Expect { places }); }
    // their windows may already be coming; each start below also waits until the processor is calm
    sleep(Duration::from_millis(700)).await;
    let open: HashSet<String> = windows().into_iter().map(|w| w.app).collect();
    let starts = plan(&saved, &open, &rules, &shell);
    if starts.is_empty() { return Ok(()) }
    if ask {
        note.show(&tr("Open the windows of the last session?"), "", &[("yes", tr("Open")), ("no", tr("No"))], 0).await?;
        if timeout(Duration::from_secs(120), note.answer()).await.ok().as_deref() != Some("yes") { note.close().await; let _ = std::fs::remove_file(guard()); return Ok(()) }
    } else {
        note.show(&tr("Opening your windows"), "", &[("cancel", tr("Cancel"))], 15000).await?;
    }
    if let Some(d) = guard().parent() { std::fs::create_dir_all(d)?; }
    std::fs::write(guard(), "")?;
    weight(25);
    let work = async {
        for (n, s) in starts.iter().enumerate() { start(n, s).await; }
    };
    let stopped = async { while note.answer().await != "cancel" {} };
    let cancelled = tokio::select! { _ = work => false, _ = stopped => true };
    if cancelled { send(Command::Expect { places: Vec::new() }) }
    // the last window is there and the processor is calm: nothing more to tell or to hold back
    note.close().await;
    weight(100);
    // the guard stays a little longer: if the last program brings the session down, the next login asks first
    if !cancelled { sleep(Duration::from_secs(3)).await; }
    let _ = std::fs::remove_file(guard());
    Ok(())
}

/// The programs share the processor among themselves; the desktop (session.slice) comes first while they start.
fn weight(w: u32) {
    if std::env::var_os("KVARTS_NO_APPLY").is_some() { return }
    let _ = std::process::Command::new("systemctl").args(["--user", "set-property", "--runtime", "app.slice", &format!("CPUWeight={w}")]).status();
}

async fn start(n: usize, s: &Start) {
    let count = || windows().iter().filter(|w| w.app == s.app).count();
    let before = count();
    send(Command::Expect { places: s.places.clone() });
    let unit = format!("--unit=app-kvarts-reopen-{}-{n}", std::process::id());
    let mut c = if std::env::var_os("KVARTS_NO_APPLY").is_some() {
        tokio::process::Command::new(&s.command[0])   // a test session has no systemd of its own
    } else {
        let mut c = tokio::process::Command::new("systemd-run");
        c.args(["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", &unit, "--", &s.command[0]]);
        c
    };
    let r = c.args(&s.command[1..])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).spawn();
    match r {
        Ok(mut c) => { tokio::spawn(async move { let _ = c.wait().await; }); }
        Err(e) => return eprintln!("kvarts-wmd: {}: {e}", s.app),
    }
    let end = Instant::now() + WINDOW;
    while Instant::now() < end && count() <= before { sleep(Duration::from_millis(200)).await; }
    // a window is there before the program is done loading
    for _ in 0..12 {
        let a = stalled();
        sleep(Duration::from_millis(250)).await;
        if stalled().saturating_sub(a) < 25_000 { break }
    }
}

/// microseconds in which some task waited for the processor
fn stalled() -> u64 {
    std::fs::read_to_string("/proc/pressure/cpu").ok().and_then(|s| s.lines().next()?.rsplit_once("total=")?.1.trim().parse().ok()).unwrap_or(0)
}

/// a notification with buttons
struct Note<'a> { conn: &'a Connection, id: u32, pressed: zbus::MessageStream }
impl<'a> Note<'a> {
    const NAME: &'static str = "org.freedesktop.Notifications";
    const PATH: &'static str = "/org/freedesktop/Notifications";
    async fn new(conn: &'a Connection) -> Result<Note<'a>> {
        let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(Self::NAME)?.member("ActionInvoked")?.build();
        Ok(Note { conn, id: 0, pressed: zbus::MessageStream::for_match_rule(rule, conn, None).await? })
    }
    async fn show(&mut self, title: &str, body: &str, buttons: &[(&str, String)], ms: i32) -> Result<()> {
        let actions: Vec<&str> = buttons.iter().flat_map(|(k, l)| [*k, l.as_str()]).collect();
        let hints = std::collections::HashMap::<&str, zbus::zvariant::Value>::new();
        self.id = self.conn.call_method(Some(Self::NAME), Self::PATH, Some(Self::NAME), "Notify", &("Kvarts", 0u32, "view-restore", title, body, actions, hints, ms)).await?.body().deserialize()?;
        Ok(())
    }
    async fn answer(&mut self) -> String {
        while let Some(m) = self.pressed.next().await {
            if let Ok((id, key)) = m.and_then(|m| m.body().deserialize::<(u32, String)>()) { if id == self.id { return key } }
        }
        std::future::pending().await
    }
    async fn close(&self) {
        let _ = self.conn.call_method(Some(Self::NAME), Self::PATH, Some(Self::NAME), "CloseNotification", &self.id).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        toml::from_str(concat!(include_str!("../../../restore/ghostty.toml"), include_str!("../../../restore/claude.toml"))).unwrap()
    }
    fn saved(app: &str) -> Saved { Saved { desktop: app.into(), place: Place { app: app.into(), ..Default::default() }, ..Default::default() } }

    #[test]
    fn a_process_line_is_read_past_a_name_with_brackets() {
        assert_eq!(parse_stat("5 (a) b (c)) S 3 5 5 34816 77 4194304 1"), Some((3, 34816, 77)));
        assert_eq!(parse_stat("nonsense"), None);
    }

    #[test]
    fn a_conversation_goes_on_in_the_users_shell() {
        let r = rules();
        let tab = Tab { dir: "/tmp".into(), program: "claude".into(), id: "ab-12".into() };
        let c = terminal_command(&r.terminal[0], &tab, r.program("claude"), "/bin/fish");
        assert_eq!(c, ["ghostty", "+new-window", "--working-directory=/tmp", "-e", "/bin/fish", "-ic", "'claude' '--resume' 'ab-12'; exec '/bin/fish'"]);
        assert_eq!(terminal_command(&r.terminal[0], &tab, None, "/bin/fish").len(), 3);
    }

    #[test]
    fn an_id_that_could_be_a_command_is_refused() {
        let r = rules();
        for id in ["", "--dangerous", "a;rm -rf ~", "$(x)", "a'b", "a b"] {
            let tab = Tab { dir: "/tmp".into(), program: "claude".into(), id: id.into() };
            assert_eq!(terminal_command(&r.terminal[0], &tab, r.program("claude"), "/bin/sh").len(), 3, "{id:?}");
        }
    }

    #[test]
    fn a_program_starts_once_minimized_last_and_open_or_autostarted_ones_never() {
        let mut low = saved("low"); low.place.minimized = true;
        let mut auto = saved("auto"); auto.autostart = true;
        let p = plan(&[low, saved("web"), saved("web"), auto, saved("open")], &["open".to_string()].into(), &rules(), "/bin/sh");
        assert_eq!(p.iter().map(|s| (s.app.as_str(), s.places.len())).collect::<Vec<_>>(), [("web", 2), ("low", 1)]);
    }

    #[test]
    fn each_shell_gets_a_window_and_a_conversation_only_one() {
        let mut t = saved("com.mitchellh.ghostty");
        t.terminal = Some(Tab { dir: "/".into(), program: "claude".into(), id: "x1".into() });
        let p = plan(&[t.clone(), t], &HashSet::new(), &rules(), "/bin/sh");
        assert_eq!(p.iter().map(|s| s.command.len()).collect::<Vec<_>>(), [7, 3]);
    }

    /// in a running Kvarts session: `cargo test -p kvarts-wmd -- --ignored --nocapture live`
    #[tokio::test]
    #[ignore]
    async fn live_what_would_be_remembered_now() {
        let conn = Connection::session().await.unwrap();
        println!("may write: {}", may_write(&conn).await);
        for s in tokio::task::spawn_blocking(|| collect(&windows(), &mut Ids::default(), &Rules::load(), &[])).await.unwrap() {
            println!("{} autostart={} terminal={:?}", s.desktop, s.autostart, s.terminal.map(|t| (t.program, t.id.len())));
        }
    }

    #[test]
    fn no_title_is_written() {
        let w = Window { app: "a".into(), title: "secret".into(), pid: 1, ..Default::default() };
        assert!(!serde_json::to_string(&Saved { place: place(&w), ..Default::default() }).unwrap().contains("secret"));
    }
}
