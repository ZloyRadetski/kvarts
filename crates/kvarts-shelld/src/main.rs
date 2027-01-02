//! kvarts-shelld — what the UI slots share, and their supervisor (docs/ARCHITECTURE.md §7).
//!
//! Every UI slot (panel, launcher, notifications, wallpaper) is its own Quickshell process, started by
//! systemd as `kvarts-slot@<slot>.service`. systemd restarts a slot that dies and gives up after 4 starts in a
//! minute (`StartLimitBurst`), running `kvarts-slot-failed@<slot>.service` (= `kvarts-ctl slot-failed`). This
//! daemon does the rest:
//!
//! * **shared state** on `shell.sock`: which popup (launcher, session menu, clipboard; `popup` in slots.toml) is open,
//!   one at a time. Their shortcuts arrive from kvarts-wmd (`wm.sock`) and are handled here, so it works whatever the other slots are doing;
//! * **a changed package** restarts only its slot: when `slots.<slot>` in configd's snapshot resolves to another
//!   package, `kvarts-slot@<slot>` is restarted;
//! * **failures**: a slot that systemd gave up on, whose package did not load (`LoadFailed`), or that stopped
//!   sending `Alive` (hung) has its package disabled (`kvarts_config::disabled`; configd then resolves the slot to the
//!   default package), the user gets a notification with "Details" and "Enable again". A default package that fails
//!   is not disabled (nothing is left to fall back to): the user is told, and the slot stays stopped.
mod picker;
mod screen_pick;

use anyhow::Result;
use futures_util::StreamExt;
use kvarts_proto::{ConfigEvent, ShellCommand, ShellEvent};
use serde_json::Value;
use std::{
    collections::HashMap,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::UnixStream,
    sync::{broadcast, mpsc},
};

/// the wallpaper and file-manager run as slot processes without their own package kind in slots.toml;
/// `aux` consolidates lightweight utility slots into one shared software-rendered process to save ~350 MiB RAM
const WALLPAPER: &str = "wallpaper";
const FILE_MANAGER: &str = "file-manager";
const AUX: &str = "aux";
const AUX_SLOTS: &[&str] = &["osd", "session-menu", "clipboard", "shelf", "overview", "recorder", "shortcuts", "file-picker", "file-manager"];

/// the UI slots that run as `kvarts-slot@<name>.service`: `process = true` in slots.toml, plus the wallpaper
fn slot_names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        names_of(&kvarts_config::slots::Slots::load())
    })
}

/// a chosen package that another slot's process loads (the desktop: the colour picker)
fn hosted(slots: &kvarts_config::slots::Slots, slot: &str) -> bool {
    matches!(slot, "color-picker" | "looks") && slots.get(slot).is_some()
}

fn names_of(slots: &kvarts_config::slots::Slots) -> Vec<String> {
    let mut v = slots.processes();
    if v.is_empty() {
        // an installed slots.toml from before `process` existed: the built-in one knows them
        v = kvarts_config::slots::Slots::builtin().processes();
    }
    v.push(WALLPAPER.to_string());
    v.push(FILE_MANAGER.to_string());
    v.push(AUX.to_string());
    v
}
/// a slot that has sent `Alive` and is silent for this long is hung (it beats every 2 s)
const HANG_AFTER: Duration = Duration::from_secs(12);
/// a second hang within this time disables the package
const HANG_WINDOW: Duration = Duration::from_secs(600);
const APP: &str = "Kvarts";

/// The open popup ("" = none): popups take the whole keyboard, so opening one closes the other.
#[derive(Default, Clone, PartialEq)]
struct Open(String);

impl Open {
    /// `open`: None = toggle
    fn set(&self, popup: &str, open: Option<bool>) -> Open {
        let is = self.0 == popup;
        match open.unwrap_or(!is) {
            true => Open(popup.into()),
            false if is => Open::default(),
            false => self.clone(),
        }
    }

    fn snapshot(&self, output: &str, revealed: bool) -> ShellEvent {
        ShellEvent::Snapshot { popup: self.0.clone(), output: output.into(), revealed }
    }
}

#[derive(Default)]
struct State {
    open: Open,
    /// the screen under the pointer when a popup's shortcut was pressed; "" when opened another way
    output: String,
    /// only the slot tables extracted from configd's snapshot (global + per-screen)
    slot_global: HashMap<String, (String, String)>,
    slot_screens: HashMap<String, Vec<(String, String)>>,
    /// per slot: the packages in use (to notice a change)
    sigs: HashMap<String, String>,
    /// per slot: (pid, when it last beat)
    beats: HashMap<String, (u32, Instant)>,
    hangs: HashMap<String, Vec<Instant>>,
    /// notification id → (slot, package) it is about
    notes: HashMap<u32, (String, String)>,
    /// slot → when a failure of its default package was last announced
    gave_up: HashMap<String, Instant>,
    /// true once core startup slots (wallpaper + panel) have checked in, or after the startup deadline
    revealed: bool,
    /// currently started standalone extensions: id → (signature, gpu)
    exts: HashMap<String, (String, bool)>,
    /// extensions waiting to start once `revealed` becomes true
    pending_exts: HashMap<String, (String, bool)>,
    /// latest known gpu flag for each installed extension id
    ext_gpu: HashMap<String, bool>,
}

struct Core {
    st: Mutex<State>,
    events: broadcast::Sender<ShellEvent>,
    bus: tokio::sync::OnceCell<zbus::Connection>,
    /// the popups of slots.toml (`popup = "…"`)
    popups: Vec<String>,
    /// the colour picker (picker.rs)
    picker: Mutex<picker::Picker>,
    /// the fullscreen screen/region/window picker (screen_pick.rs)
    screen_picker: Mutex<screen_pick::ScreenPicker>,
}

fn log(m: impl std::fmt::Display) {
    eprintln!("kvarts-shelld: {m}");
}

fn ext_unit(id: &str, gpu: bool) -> String {
    if gpu {
        format!("kvarts-ext-gpu@{id}.service")
    } else {
        format!("kvarts-ext@{id}.service")
    }
}

fn unit(slot: &str) -> String {
    let host = if slot == "notifications" {
        "launcher"
    } else if AUX_SLOTS.contains(&slot) {
        AUX
    } else {
        slot
    };
    format!("kvarts-slot@{host}.service")
}

fn systemctl(args: &[&str]) -> String {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn restart_slot(slot: &str) {
    log(format!("restarting {}", unit(slot)));
    // a slot that systemd gave up on refuses to start until the failure is forgotten
    systemctl(&["reset-failed", &unit(slot)]);
    systemctl(&["restart", &unit(slot)]);
}

enum ExtAction {
    Start(String, bool),
    Stop(String, bool),
    Restart(String, bool),
}

fn run_ext_actions(actions: Vec<ExtAction>) {
    for a in actions {
        match a {
            ExtAction::Start(id, gpu) => {
                let u = ext_unit(&id, gpu);
                log(format!("starting {u}"));
                systemctl(&["reset-failed", &u]);
                systemctl(&["start", &u]);
            }
            ExtAction::Stop(id, gpu) => {
                let u = ext_unit(&id, gpu);
                log(format!("stopping {u}"));
                systemctl(&["stop", &u]);
            }
            ExtAction::Restart(id, gpu) => {
                let u = ext_unit(&id, gpu);
                log(format!("restarting {u}"));
                systemctl(&["reset-failed", &u]);
                systemctl(&["restart", &u]);
            }
        }
    }
}

/// extract active extensions (`id → (sig, gpu)`) and all known `id → gpu` from configd's `ext_pkgs`
fn parse_extensions(values: &Value) -> (HashMap<String, (String, bool)>, HashMap<String, bool>) {
    let mut active = HashMap::new();
    let mut gpus = HashMap::new();
    if let Some(o) = values["ext_pkgs"].as_object() {
        for (id, entry) in o {
            if !kvarts_config::manifest::Manifest::valid_id(id) {
                continue;
            }
            let gpu = entry["gpu"].as_bool().unwrap_or(false);
            gpus.insert(id.clone(), gpu);
            if entry["active"].as_bool().unwrap_or(false) {
                let url = entry["url"].as_str().unwrap_or("");
                let ver = entry["version"].as_str().unwrap_or("");
                if !url.is_empty() {
                    active.insert(id.clone(), (format!("{url}|{ver}|{gpu}"), gpu));
                }
            }
        }
    }
    (active, gpus)
}

/// discover already-running extension units in systemd (for idempotent reconciliation after a shelld restart)
fn discover_running_extensions() -> HashMap<String, bool> {
    let out = systemctl(&["list-units", "--plain", "--no-legend", "--state=active,activating,reloading", "kvarts-ext@*.service", "kvarts-ext-gpu@*.service"]);
    let mut running = HashMap::new();
    for line in out.lines() {
        let Some(unit_name) = line.split_whitespace().next() else { continue };
        if let Some(id) = unit_name.strip_prefix("kvarts-ext-gpu@").and_then(|s| s.strip_suffix(".service")) {
            running.insert(id.to_string(), true);
        } else if let Some(id) = unit_name.strip_prefix("kvarts-ext@").and_then(|s| s.strip_suffix(".service")) {
            running.insert(id.to_string(), false);
        }
    }
    running
}

fn diff_extensions(old: &HashMap<String, (String, bool)>, new: &HashMap<String, (String, bool)>) -> Vec<ExtAction> {
    let mut actions = vec![];
    for (id, (_, old_gpu)) in old {
        if !new.contains_key(id) {
            actions.push(ExtAction::Stop(id.clone(), *old_gpu));
        }
    }
    for (id, (new_sig, new_gpu)) in new {
        match old.get(id) {
            None => actions.push(ExtAction::Start(id.clone(), *new_gpu)),
            Some((_, old_gpu)) if old_gpu != new_gpu => {
                actions.push(ExtAction::Stop(id.clone(), *old_gpu));
                actions.push(ExtAction::Start(id.clone(), *new_gpu));
            }
            Some((old_sig, _)) if old_sig != new_sig => {
                actions.push(ExtAction::Restart(id.clone(), *new_gpu));
            }
            Some(_) => {}
        }
    }
    actions
}

// ---- what configd says about the slots ---------------------------------------------

/// `package|file|fallback_from` of what the slot resolves to, globally and on every monitor (sorted, no duplicates:
/// a monitor that appears with the same choice is no change)
fn signature(values: &Value, slot: &str) -> String {
    let mut v: Vec<String> = vec![];
    let mut add = |s: &Value| {
        if !s.is_object() {
            return;
        }
        let f = |k: &str| s[k].as_str().unwrap_or("").to_string();
        v.push(format!("{}|{}|{}", f("package"), f("file"), f("fallback_from")));
    };
    add(&values["slots"][slot]);
    if let Some(o) = values["screens"].as_object() {
        for s in o.values() {
            add(&s["values"]["slots"][slot]);
        }
    }
    v.sort();
    v.dedup();
    v.join(";")
}

impl Core {
    fn unit_of(&self, slot: &str) -> String {
        if let Some(id) = slot.strip_prefix("ext:") {
            let gpu = self.st.lock().unwrap().ext_gpu.get(id).copied().unwrap_or(false);
            ext_unit(id, gpu)
        } else {
            unit(slot)
        }
    }

    fn start_pending_extensions(&self) {
        let desired = {
            let mut st = self.st.lock().unwrap();
            let desired = std::mem::take(&mut st.pending_exts);
            st.exts = desired.clone();
            desired
        };
        tokio::task::spawn_blocking(move || {
            // reconcile with any extension units that were already running before shelld started:
            // stop orphans that are no longer desired, start newly desired ones, leave matching active ones undisturbed
            let running = discover_running_extensions();
            let mut actions = vec![];
            for (id, run_gpu) in &running {
                match desired.get(id) {
                    None => actions.push(ExtAction::Stop(id.clone(), *run_gpu)),
                    Some((_, want_gpu)) if want_gpu != run_gpu => {
                        actions.push(ExtAction::Stop(id.clone(), *run_gpu));
                        actions.push(ExtAction::Start(id.clone(), *want_gpu));
                    }
                    Some(_) => {}
                }
            }
            for (id, (_, want_gpu)) in &desired {
                if !running.contains_key(id) {
                    actions.push(ExtAction::Start(id.clone(), *want_gpu));
                }
            }
            run_ext_actions(actions);
        });
    }

    fn on_config(&self, values: Value) {
        let mut restart = vec![];
        let mut ext_actions = vec![];
        let (desired_exts, ext_gpus) = parse_extensions(&values);
        {
            let mut st = self.st.lock().unwrap();
            let mut slot_global = HashMap::new();
            let mut slot_screens: HashMap<String, Vec<(String, String)>> = HashMap::new();
            for slot in slot_names().iter().filter(|s| values["slots"][s.as_str()].is_object()) {
                let sig = signature(&values, slot);
                match st.sigs.insert(slot.to_string(), sig.clone()) {
                    Some(old) if old != sig => restart.push(slot.clone()),
                    _ => {}
                }
                let s = &values["slots"][slot.as_str()];
                slot_global.insert(
                    slot.clone(),
                    (s["package"].as_str().unwrap_or("").to_string(), s["file"].as_str().unwrap_or("").to_string()),
                );
                if let Some(o) = values["screens"].as_object() {
                    let entries: Vec<(String, String)> = o
                        .values()
                        .filter_map(|scr| {
                            let ss = &scr["values"]["slots"][slot.as_str()];
                            ss.is_object().then(|| (ss["package"].as_str().unwrap_or("").to_string(), ss["file"].as_str().unwrap_or("").to_string()))
                        })
                        .collect();
                    if !entries.is_empty() {
                        slot_screens.insert(slot.clone(), entries);
                    }
                }
            }
            st.slot_global = slot_global;
            st.slot_screens = slot_screens;
            st.ext_gpu = ext_gpus;
            if st.revealed {
                ext_actions = diff_extensions(&st.exts, &desired_exts);
                for a in &ext_actions {
                    if let ExtAction::Stop(id, _) = a {
                        st.beats.remove(&format!("ext:{id}"));
                    }
                }
                st.exts = desired_exts;
            } else {
                st.pending_exts = desired_exts;
            }
        }
        for slot in restart {
            tokio::task::spawn_blocking(move || restart_slot(&slot));
        }
        if !ext_actions.is_empty() {
            tokio::task::spawn_blocking(move || run_ext_actions(ext_actions));
        }
    }

    /// (package in use, default package, the package whose file is `url` if one is known)
    fn package_of(&self, slot: &str, url: &str) -> (String, String, Option<String>) {
        let st = self.st.lock().unwrap();
        let default = kvarts_config::slots::Slots::load().get(slot).map(|s| s.default.clone()).unwrap_or_default();
        let current = st.slot_global.get(slot).map(|(p, _)| p.clone()).unwrap_or_default();
        let by_url = if url.is_empty() {
            None
        } else {
            st.slot_global
                .get(slot)
                .filter(|(_, f)| f == url)
                .map(|(p, _)| p.clone())
                .or_else(|| {
                    st.slot_screens
                        .get(slot)
                        .and_then(|v| v.iter().find(|(_, f)| f == url).map(|(p, _)| p.clone()))
                })
                .filter(|p| !p.is_empty())
        };
        (current, default, by_url)
    }
}

// ---- notifications --------------------------------------------------------------------

fn catalog() -> Arc<kvarts_config::i18n::Catalog> {
    let st = kvarts_config::Store::load();
    kvarts_config::i18n::catalog(&kvarts_config::i18n::ui_lang(st.get("locale.lang").as_ref().and_then(|v| v.as_str())))
}

impl Core {
    async fn bus(&self) -> Option<&zbus::Connection> {
        self.bus.get_or_try_init(|| zbus::Connection::session()).await.ok()
    }

    /// show a notification through kvarts-notifyd (org.freedesktop.Notifications); `actions` = [key, label, …]
    async fn notify(&self, summary: &str, body: &str, actions: &[(&str, String)]) -> Option<u32> {
        let conn = self.bus().await?;
        let acts: Vec<String> = actions.iter().flat_map(|(k, l)| [k.to_string(), l.clone()]).collect();
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::from([("urgency", zbus::zvariant::Value::U8(1))]);
        // kvarts-notifyd may still be starting at login
        for _ in 0..10 {
            let r = conn
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    // 0 = until dismissed
                    &(APP, 0u32, "dialog-warning", summary, body, &acts, &hints, 0i32),
                )
                .await;
            match r {
                Ok(m) => return m.body().deserialize::<u32>().ok(),
                Err(e) => {
                    log(format!("notify: {e}"));
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
        None
    }

    /// "Details" / "Enable again" pressed on one of our notifications
    async fn watch_actions(self: Arc<Self>) {
        let Some(conn) = self.bus().await else { return };
        let Ok(rule) = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.Notifications")
            .and_then(|b| b.member("ActionInvoked"))
            .map(|b| b.build())
        else {
            return;
        };
        let Ok(mut stream) = zbus::MessageStream::for_match_rule(rule, conn, None).await else { return };
        while let Some(Ok(m)) = stream.next().await {
            let Ok((id, key)) = m.body().deserialize::<(u32, String)>() else { continue };
            let Some((slot, package)) = self.st.lock().unwrap().notes.get(&id).cloned() else { continue };
            match key.as_str() {
                "details" => {
                    log(format!("details of {package} ({slot})"));
                    // the slot's page of Settings shows why the default runs (or the extension's own settings card)
                    let page = match slot.as_str() {
                        "panel" => "dock".to_string(),
                        "color-picker" => "picker".to_string(),
                        "extension" => format!("extensions#{package}"),
                        s => s.to_string(),
                    };
                    let _ = Command::new("kvarts-settings").arg(page).spawn().map(|mut c| std::thread::spawn(move || { let _ = c.wait(); }));
                }
                "enable" => {
                    log(format!("enabling {package} ({slot}) again"));
                    // configd sees the file change, the slot resolves to the package again and is restarted
                    if let Err(e) = kvarts_config::disabled::enable(&slot, &package) {
                        log(format!("enable: {e:#}"));
                    }
                }
                _ => {}
            }
        }
    }
}

// ---- failures ---------------------------------------------------------------------------

enum Cause {
    /// systemd gave up restarting the slot
    Crashed,
    /// a package of the slot did not load (the QML error)
    Load { url: String, error: String },
    Hung,
}

fn signal_name(n: i32) -> String {
    match n {
        1 => "SIGHUP",
        2 => "SIGINT",
        4 => "SIGILL",
        6 => "SIGABRT",
        7 => "SIGBUS",
        8 => "SIGFPE",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        15 => "SIGTERM",
        _ => return format!("signal {n}"),
    }
    .to_string()
}

/// how the unit's last run ended, and the last error line it logged
fn describe_exit_unit(u: &str) -> String {
    let t = catalog();
    let out = systemctl(&["show", u, "-p", "ExecMainCode", "-p", "ExecMainStatus"]);
    let get = |k: &str| out.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
    let (code, status) = (get("ExecMainCode"), get("ExecMainStatus"));
    let how = match code {
        2 | 3 => signal_name(status),
        _ => kvarts_config::i18n::fill(&t.tr("exit code {n}"), &[("n", &status)]),
    };
    let log = Command::new("journalctl")
        .args(["--user", "-u", u, "--since", "-90s", "-n", "200", "-o", "cat", "--no-pager"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // an error of a QML file; not Quickshell's own words about the crash
    let last = log.lines().rev().map(strip_ansi).find(|l| l.contains(".qml") && (l.contains("ERROR") || l.contains("rror"))).map(|l| shorten(l.trim())).unwrap_or_default();
    let base = kvarts_config::i18n::fill(&t.tr("crashed 4 times in a minute ({how})"), &[("how", &how)]);
    if last.is_empty() { base } else { format!("{base}: {last}") }
}

fn describe_exit(slot: &str) -> String {
    describe_exit_unit(&unit(slot))
}

fn strip_ansi(l: &str) -> String {
    let mut out = String::new();
    let mut chars = l.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // ESC [ … letter
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// one line, not too long, without the path prefix of the package folder
fn shorten(l: &str) -> String {
    let l = l.replace("ERROR: ", "").replace("file://", "");
    let l = l.lines().next().unwrap_or("").to_string();
    let l = match l.rfind('/') {
        Some(i) if l[i..].contains(".qml") => l[i + 1..].to_string(),
        _ => l,
    };
    let mut s: String = l.chars().take(140).collect();
    if l.chars().count() > 140 {
        s.push('…');
    }
    s
}

impl Core {
    /// The desktop process also draws the look switcher (`hosted`). When it dies or hangs while the switcher is up, close
    /// the switcher, or the restarted process would load the same package again, and blame that package.
    fn close_looks(&self, slot: &str) -> bool {
        if slot != WALLPAPER || self.st.lock().unwrap().open.0 != "looks" {
            return false;
        }
        self.set_open("looks", Some(false));
        true
    }

    async fn failure(&self, slot: &str, cause: Cause) {
        // standalone extensions (`ext:<id>`) have their own isolated unit and no fallback package
        if let Some(ext_id) = slot.strip_prefix("ext:") {
            if !kvarts_config::manifest::Manifest::valid_id(ext_id) {
                return;
            }
            let t = catalog();
            let u = self.unit_of(slot);
            let reason = match &cause {
                Cause::Crashed => tokio::task::spawn_blocking(move || describe_exit_unit(&u)).await.unwrap_or_default(),
                Cause::Load { error, .. } => kvarts_config::i18n::fill(&t.tr("did not load: {error}"), &[("error", &shorten(error))]),
                Cause::Hung => t.tr("stopped responding"),
            };
            log(format!("extension \"{ext_id}\" failed: {reason}"));
            if kvarts_config::disabled::get("extension", ext_id).is_some() {
                return;
            }
            if let Err(e) = kvarts_config::disabled::disable("extension", ext_id, &reason) {
                log(format!("cannot save the disabled list: {e:#}"));
                return;
            }
            // stop immediately so a broken extension does not keep restarting while configd picks up disabled.toml
            let eid = ext_id.to_string();
            {
                let mut st = self.st.lock().unwrap();
                st.exts.remove(&eid);
                st.beats.remove(slot);
            }
            tokio::task::spawn_blocking(move || {
                systemctl(&["stop", &ext_unit(&eid, false)]);
                systemctl(&["stop", &ext_unit(&eid, true)]);
            });
            let summary = kvarts_config::i18n::fill(&t.tr("Package {name} disabled"), &[("name", &ext_id)]);
            let id = self.notify(&summary, &reason, &[("details", t.tr("Details")), ("enable", t.tr("Enable again"))]).await;
            if let Some(id) = id {
                self.st.lock().unwrap().notes.insert(id, ("extension".to_string(), ext_id.to_string()));
            }
            return;
        }
        // a package without a process of its own (the colour picker's look) can only fail to load
        let own = slot_names().iter().any(|s| s == slot);
        // the look switcher is also blamed for what happened to its host, see `close_looks`
        if !own && !((matches!(cause, Cause::Load { .. }) || slot == "looks") && hosted(&kvarts_config::slots::Slots::load(), slot)) {
            return;
        }
        let t = catalog();
        let url = if let Cause::Load { url, .. } = &cause { url.clone() } else { String::new() };
        let (current, default, by_url) = self.package_of(slot, &url);
        let package = by_url.unwrap_or(current);
        let reason = match &cause {
            Cause::Crashed => {
                let s = if own { slot } else { WALLPAPER }.to_string();
                tokio::task::spawn_blocking(move || describe_exit(&s)).await.unwrap_or_default()
            }
            Cause::Load { error, .. } => kvarts_config::i18n::fill(&t.tr("did not load: {error}"), &[("error", &shorten(error))]),
            Cause::Hung => t.tr("stopped responding"),
        };
        log(format!("{slot}: package \"{package}\" failed: {reason}"));
        // wallpaper has no package; the default package has nothing to fall back to
        if package.is_empty() || package == default {
            {
                let mut st = self.st.lock().unwrap();
                if st.gave_up.get(slot).is_some_and(|w| w.elapsed() < Duration::from_secs(30)) {
                    return;
                }
                st.gave_up.insert(slot.to_string(), Instant::now());
            }
            let name = if package.is_empty() { slot.to_string() } else { package.clone() };
            let body = kvarts_config::i18n::fill(
                &t.tr("{reason}. Nothing is left to fall back to. See the journal: journalctl --user -u {unit}"),
                &[("reason", &reason), ("unit", &unit(if own { slot } else { WALLPAPER }))],
            );
            let summary = kvarts_config::i18n::fill(&t.tr("{name} keeps failing"), &[("name", &name)]);
            self.notify(&summary, &body, &[]).await;
            return;
        }
        // already switched off: the slot's several windows each report a load error
        if kvarts_config::disabled::get(slot, &package).is_some() {
            return;
        }
        if let Err(e) = kvarts_config::disabled::disable(slot, &package, &reason) {
            log(format!("cannot save the disabled list: {e:#}"));
            return;
        }
        let body = format!("{reason}\n{}", kvarts_config::i18n::fill(&t.tr("The default package is used instead: {default}."), &[("default", &default)]));
        let summary = kvarts_config::i18n::fill(&t.tr("Package {name} disabled"), &[("name", &package)]);
        let id = self.notify(&summary, &body, &[("details", t.tr("Details")), ("enable", t.tr("Enable again"))]).await;
        if let Some(id) = id {
            self.st.lock().unwrap().notes.insert(id, (slot.to_string(), package));
        }
    }

    /// slots whose main thread stopped answering: kill them (systemd restarts them), disable the package when it repeats
    async fn watch_hangs(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let stale: Vec<(String, u32)> = {
                let st = self.st.lock().unwrap();
                st.beats.iter().filter(|(_, (_, at))| at.elapsed() > HANG_AFTER).map(|(s, (p, _))| (s.clone(), *p)).collect()
            };
            for (slot, pid) in stale {
                self.st.lock().unwrap().beats.remove(&slot);
                // gone or zombie: it died, systemd deals with it; stopped or stuck: it is hung
                let alive = std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| s.rsplit(')').next().is_some_and(|r| !r.trim_start().starts_with('Z')));
                if !alive {
                    continue;
                }
                log(format!("{slot} (pid {pid}) does not answer: killing it"));
                // through systemd, never a raw kill of a pid: the unit is the slot's own
                let u = self.unit_of(&slot);
                let _ = tokio::task::spawn_blocking(move || systemctl(&["kill", "--signal=KILL", &u])).await;
                let slot = if self.close_looks(&slot) { "looks".to_string() } else { slot };
                let repeated = {
                    let mut st = self.st.lock().unwrap();
                    let h = st.hangs.entry(slot.clone()).or_default();
                    h.retain(|t| t.elapsed() < HANG_WINDOW);
                    h.push(Instant::now());
                    h.len() >= 2
                };
                if repeated {
                    self.failure(&slot, Cause::Hung).await;
                }
            }
        }
    }
}

// ---- sockets -------------------------------------------------------------------------------

/// read the lines of a daemon's socket, reconnecting forever
async fn follow(name: &'static str, mut on_line: impl FnMut(String)) {
    loop {
        if let Ok(s) = UnixStream::connect(kvarts_ipc::runtime_dir().join(format!("{name}.sock"))).await {
            let mut lines = BufReader::new(s).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                on_line(l);
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

impl Core {
    /// `open`: None = toggle. An unknown popup is ignored.
    fn set_open(&self, popup: &str, open: Option<bool>) {
        if !self.popups.iter().any(|p| p == popup) {
            log(format!("unknown popup {popup:?}, ignored"));
            return;
        }
        let mut st = self.st.lock().unwrap();
        let new = st.open.set(popup, open);
        if new != st.open {
            log(format!("popup {:?}", new.0));
            st.open = new;
            let _ = self.events.send(st.open.snapshot(&st.output, st.revealed));
        }
    }

    async fn handle(&self, c: ShellCommand, peer: Option<u32>, peer_slot: Option<String>) {
        match c {
            ShellCommand::Toggle { popup } => {
                self.st.lock().unwrap().output.clear();
                self.set_open(&popup, None)
            }
            ShellCommand::Set { popup, open } => self.set_open(&popup, Some(open)),
            ShellCommand::Launched { app } => {
                if !app.is_empty() && app.len() <= 255 && !app.contains(char::is_control) {
                    let _ = self.events.send(ShellEvent::Launched { app });
                }
            }
            ShellCommand::Alive { slot, pid: _ } => {
                // the pid the client claims is ignored: the kernel's peer credentials (already verified at accept)
                // must belong to that slot's own unit
                let valid = if slot.starts_with("ext:") {
                    peer_slot.as_deref() == Some(slot.as_str())
                } else {
                    peer_slot
                        .as_deref()
                        .is_some_and(|s| slot_names().iter().any(|k| k == &slot) && format!("kvarts-slot@{s}.service") == unit(&slot))
                };
                let Some(pid) = peer.filter(|_| valid) else { return };
                let just_revealed = {
                    let mut st = self.st.lock().unwrap();
                    st.beats.insert(slot, (pid, Instant::now()));
                    if !st.revealed && st.beats.contains_key("wallpaper") && st.beats.contains_key("panel") {
                        st.revealed = true;
                        let _ = self.events.send(st.open.snapshot(&st.output, true));
                        true
                    } else {
                        false
                    }
                };
                if just_revealed {
                    self.start_pending_extensions();
                }
            }
            ShellCommand::LoadFailed { slot, url, reason } => self.failure(&slot, Cause::Load { url, error: reason }).await,
            ShellCommand::SlotFailed { slot } => {
                self.st.lock().unwrap().beats.remove(&slot);
                if self.close_looks(&slot) {
                    self.failure("looks", Cause::Crashed).await;
                    // the default package is in the configuration by then
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    tokio::task::spawn_blocking(move || restart_slot(&slot));
                } else {
                    self.failure(&slot, Cause::Crashed).await
                }
            }
            ShellCommand::PickHost
            | ShellCommand::Pick { .. }
            | ShellCommand::PickCancel { .. }
            | ShellCommand::PickAnswer { .. }
            | ShellCommand::ScreenPickHost
            | ShellCommand::ScreenPick { .. }
            | ShellCommand::ScreenPickCancel { .. }
            | ShellCommand::ScreenPickAnswer { .. }
            | ShellCommand::ShotEdit(..) => {}
        }
    }
}

#[cfg(test)]
fn cgroup_has_slot(cgroup: &str, slot: &str) -> bool {
    let want = unit(slot);
    cgroup.split('/').any(|p| p.trim() == want)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (events, _) = broadcast::channel(8);
    let core = Arc::new(Core { st: Mutex::new(State::default()), events: events.clone(), bus: Default::default(), popups: kvarts_config::slots::Slots::load().popups(), picker: Default::default(), screen_picker: Default::default() });

    // configd: which package each slot resolves to
    let c = core.clone();
    tokio::spawn(async move {
        follow("config", move |l| {
            if let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str::<ConfigEvent>(&l) {
                c.on_config(values);
            }
        })
        .await
    });
    // kvarts-wmd: the global shortcuts of the launcher (Meta+Space, Alt+F1) and the session menu (Ctrl+Alt+Delete)
    let c = core.clone();
    tokio::spawn(async move {
        follow("wm", move |l| {
            if l.contains("\"shortcut\"") {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    if let (Some("shortcut"), Some(name)) = (v["type"].as_str(), v["name"].as_str()) {
                        if c.popups.iter().any(|p| p == name) {
                            c.st.lock().unwrap().output = v["output"].as_str().unwrap_or("").into();
                            c.set_open(name, None)
                        }
                    }
                }
            }
        })
        .await
    });
    tokio::spawn(core.clone().watch_actions());
    tokio::spawn(core.clone().watch_hangs());

    let (tx, mut rx) = mpsc::unbounded_channel::<(ShellCommand, Option<u32>, Option<String>)>();
    let c = core.clone();
    tokio::spawn(async move {
        while let Some((cmd, peer, slot)) = rx.recv().await {
            // a failure notification can take a while: do not hold up the next command
            let c = c.clone();
            tokio::spawn(async move { c.handle(cmd, peer, slot).await });
        }
    });
    let c = core.clone();
    tokio::spawn(async move {
        // only for a desktop that never reports: told too early, the slots load after it and come in without animation
        tokio::time::sleep(Duration::from_secs(6)).await;
        let just_revealed = {
            let mut st = c.st.lock().unwrap();
            if !st.revealed {
                st.revealed = true;
                let _ = c.events.send(st.open.snapshot(&st.output, true));
                true
            } else {
                false
            }
        };
        if just_revealed {
            c.start_pending_extensions();
        }
    });
    let c = core.clone();
    let snapshot: kvarts_ipc::Snapshot<ShellEvent> = Arc::new(move || {
        let st = c.st.lock().unwrap();
        st.open.snapshot(&st.output, st.revealed)
    });
    let pick = core.clone();
    let on_cmd: kvarts_ipc::OnCommandFrom<ShellCommand, ShellEvent> = Arc::new(move |c, from| {
        // the picker's commands are handled here, in order with each other and with the connection closing
        if let Some(c) = pick.picker.lock().unwrap().handle(c, from) {
            if let Some(c) = pick.screen_picker.lock().unwrap().handle(c, from) {
                let _ = tx.send((c, from.pid, from.slot.clone()));
            }
        }
    });
    let pick = core.clone();
    let on_gone: kvarts_ipc::OnGone = Arc::new(move |id| {
        pick.picker.lock().unwrap().gone(id);
        pick.screen_picker.lock().unwrap().gone(id);
    });
    tokio::select! {
        r = kvarts_ipc::serve_clients("shell", events, snapshot, on_cmd, on_gone) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cgroup_must_name_the_slot_unit() {
        let cg = "0::/user.slice/user-1000.slice/user@1000.service/session.slice/kvarts-slot@panel.service\n";
        assert!(cgroup_has_slot(cg, "panel"));
        assert!(!cgroup_has_slot(cg, "launcher"));
        assert!(!cgroup_has_slot("0::/app.slice/konsole.scope", "panel"));
    }

    use serde_json::json;

    #[test]
    fn slot_list_comes_from_slots_toml() {
        let names = names_of(&kvarts_config::slots::Slots::builtin());
        let mut got: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        got.sort();
        let mut want = vec!["panel", "launcher", "notifications", "wallpaper", "osd", "polkit", "session-menu", "clipboard", "shelf", "file-picker", "file-manager", "overview", "recorder", "shortcuts", "aux"];
        want.sort();
        assert_eq!(got, want);
    }

    fn slot(p: &str) -> Value {
        json!({ "package": p, "file": format!("file:///{p}/Main.qml"), "fallback_from": "" })
    }

    /// a monitor that comes with the same choice is no change; another package on one monitor is
    #[test]
    fn the_picker_look_reports_without_a_unit_of_its_own() {
        let slots = kvarts_config::slots::Slots::builtin();
        assert!(hosted(&slots, "color-picker") && hosted(&slots, "looks"));
        assert!(!slot_names().iter().any(|s| s == "color-picker"));
        assert!(!hosted(&slots, "widget") && !hosted(&slots, "nonsense"));
    }

    #[test]
    fn signature_follows_the_packages_in_use() {
        let mut v = json!({ "slots": { "panel": slot("kvarts") }, "screens": {} });
        let a = signature(&v, "panel");
        v["screens"]["DP-1"] = json!({ "values": { "slots": { "panel": slot("kvarts") } } });
        assert_eq!(signature(&v, "panel"), a);
        v["screens"]["DP-2"] = json!({ "values": { "slots": { "panel": slot("topbar") } } });
        assert_ne!(signature(&v, "panel"), a);
        // other slots do not matter
        assert_eq!(signature(&v, "launcher"), "");
    }

    #[test]
    fn opening_one_popup_closes_another() {
        let o = Open::default().set("launcher", None);
        assert_eq!(o.0, "launcher");
        let o = o.set("session_menu", None);
        assert_eq!(o.0, "session_menu");
        // closing the other one says nothing about this one
        assert_eq!(o.set("launcher", Some(false)).0, "session_menu");
        assert_eq!(o.set("session_menu", None).0, "");
        assert_eq!(o.set("clipboard", Some(true)).0, "clipboard");
    }

    #[test]
    fn unknown_popup_is_ignored() {
        let (events, _) = broadcast::channel(8);
        let core = Core { st: Mutex::new(State::default()), events, bus: Default::default(), popups: vec!["launcher".into()], picker: Default::default(), screen_picker: Default::default() };
        core.set_open("nope", Some(true));
        assert_eq!(core.st.lock().unwrap().open.0, "");
        core.set_open("launcher", None);
        assert_eq!(core.st.lock().unwrap().open.0, "launcher");
    }

    #[test]
    fn errors_are_one_short_line() {
        assert_eq!(shorten("ERROR: file:///home/u/.local/share/kvarts/panels/x/Main.qml:3:5: Unexpected token"), "Main.qml:3:5: Unexpected token");
        assert_eq!(shorten("first\nsecond"), "first");
        assert_eq!(strip_ansi("\u{1b}[31m ERROR\u{1b}[0m: x"), " ERROR: x");
        assert!(shorten(&"x".repeat(300)).chars().count() <= 141);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::json;

    fn core(popups: &[&str]) -> (Core, broadcast::Receiver<ShellEvent>) {
        let (events, rx) = broadcast::channel(16);
        (Core { st: Mutex::new(State::default()), events, bus: Default::default(), popups: popups.iter().map(|s| s.to_string()).collect(), picker: Default::default(), screen_picker: Default::default() }, rx)
    }
    fn popup_of(e: ShellEvent) -> (String, String) {
        match e { ShellEvent::Snapshot { popup, output, .. } => (popup, output), #[allow(unreachable_patterns)] _ => panic!("not a snapshot") }
    }

    #[test]
    fn a_dying_desktop_with_the_switcher_up_closes_it() {
        let (core, mut rx) = core(&["looks", "launcher"]);
        assert!(!core.close_looks(WALLPAPER), "nothing is open");
        core.set_open("looks", Some(true));
        rx.try_recv().unwrap();
        assert!(!core.close_looks("panel"), "another process");
        assert!(core.close_looks(WALLPAPER));
        assert_eq!(popup_of(rx.try_recv().unwrap()).0, "");
        core.set_open("launcher", Some(true));
        assert!(!core.close_looks(WALLPAPER), "another popup");
    }

    #[test]
    fn open_toggle_semantics() {
        let o = Open::default();
        assert_eq!(o.set("a", None).0, "a");
        assert_eq!(o.set("a", None).set("a", None).0, "");
        assert_eq!(o.set("a", Some(false)).0, "");
        assert_eq!(o.set("a", Some(true)).set("a", Some(true)).0, "a");
        assert_eq!(o.set("a", Some(true)).set("b", Some(false)).0, "a");
    }

    #[test]
    fn open_snapshot_carries_popup_and_output() {
        let e = Open("launcher".into()).snapshot("DP-1", true);
        assert_eq!(popup_of(e), ("launcher".into(), "DP-1".into()));
    }

    #[test]
    fn set_open_broadcasts_only_on_change() {
        let (c, mut rx) = core(&["launcher", "clipboard"]);
        c.set_open("launcher", None);
        assert_eq!(popup_of(rx.try_recv().unwrap()).0, "launcher");
        c.set_open("launcher", Some(true));
        assert!(rx.try_recv().is_err());
        c.set_open("clipboard", Some(true));
        assert_eq!(popup_of(rx.try_recv().unwrap()).0, "clipboard");
        c.set_open("clipboard", None);
        assert_eq!(popup_of(rx.try_recv().unwrap()).0, "");
        // closing something that is not open: no event
        c.set_open("launcher", Some(false));
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_launch_is_told_to_every_slot() {
        let (c, mut rx) = core(&[]);
        for bad in ["", "a\nb", &"x".repeat(256)] {
            c.handle(ShellCommand::Launched { app: bad.into() }, None, None).await;
        }
        assert!(rx.try_recv().is_err());
        c.handle(ShellCommand::Launched { app: "firefox".into() }, None, None).await;
        assert_eq!(rx.try_recv().unwrap(), ShellEvent::Launched { app: "firefox".into() });
    }
    #[test]
    fn set_open_unknown_popup_sends_nothing() {
        let (c, mut rx) = core(&["launcher"]);
        c.set_open("", Some(true));
        c.set_open("Launcher", Some(true));
        c.set_open("nope", None);
        assert!(rx.try_recv().is_err());
        assert_eq!(c.st.lock().unwrap().open.0, "");
    }

    #[test]
    fn set_open_includes_stored_output() {
        let (c, mut rx) = core(&["launcher"]);
        c.st.lock().unwrap().output = "HDMI-1".into();
        c.set_open("launcher", None);
        assert_eq!(popup_of(rx.try_recv().unwrap()), ("launcher".into(), "HDMI-1".into()));
    }

    #[test]
    fn no_popups_known_means_nothing_opens() {
        let (c, mut rx) = core(&[]);
        c.set_open("launcher", None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn unit_names() {
        assert_eq!(unit("panel"), "kvarts-slot@panel.service");
        assert_eq!(unit("session-menu"), "kvarts-slot@aux.service");
        assert_eq!(unit("aux"), "kvarts-slot@aux.service");
        assert_eq!(ext_unit("activate-linux", false), "kvarts-ext@activate-linux.service");
        assert_eq!(ext_unit("shader-hud", true), "kvarts-ext-gpu@shader-hud.service");
    }

    #[test]
    fn extension_diff_starts_stops_restarts_and_switches_gpu() {
        let mut old = HashMap::new();
        old.insert("keep".into(), ("u1|1|false".into(), false));
        old.insert("update".into(), ("u2|1|false".into(), false));
        old.insert("drop".into(), ("u3|1|false".into(), false));
        old.insert("flip".into(), ("u4|1|false".into(), false));

        let mut new = HashMap::new();
        new.insert("keep".into(), ("u1|1|false".into(), false));
        new.insert("update".into(), ("u2|2|false".into(), false));
        new.insert("add".into(), ("u5|1|true".into(), true));
        new.insert("flip".into(), ("u4|1|true".into(), true));

        let actions = diff_extensions(&old, &new);
        let tags: Vec<String> = actions
            .iter()
            .map(|a| match a {
                ExtAction::Start(id, g) => format!("start:{id}:{g}"),
                ExtAction::Stop(id, g) => format!("stop:{id}:{g}"),
                ExtAction::Restart(id, g) => format!("restart:{id}:{g}"),
            })
            .collect();
        assert!(tags.contains(&"stop:drop:false".into()));
        assert!(tags.contains(&"start:add:true".into()));
        assert!(tags.contains(&"restart:update:false".into()));
        assert!(tags.contains(&"stop:flip:false".into()));
        assert!(tags.contains(&"start:flip:true".into()));
        assert!(!tags.iter().any(|t| t.contains("keep")));
    }

    #[test]
    fn parse_extensions_ignores_inactive_and_invalid_ids() {
        let v = json!({
            "ext_pkgs": {
                "activate-linux": { "url": "file:///a/Main.qml", "version": "1.0.0", "gpu": false, "active": true },
                "disabled-ext": { "url": "file:///b/Main.qml", "version": "1.0.0", "gpu": false, "active": false },
                "../evil": { "url": "file:///c/Main.qml", "version": "1.0.0", "gpu": false, "active": true }
            }
        });
        let (active, gpus) = parse_extensions(&v);
        assert_eq!(active.len(), 1);
        assert!(active.contains_key("activate-linux"));
        assert_eq!(gpus.get("activate-linux"), Some(&false));
        assert_eq!(gpus.get("disabled-ext"), Some(&false));
        assert!(!gpus.contains_key("../evil"));
    }

    #[test]
    fn signal_names() {
        assert_eq!(signal_name(9), "SIGKILL");
        assert_eq!(signal_name(11), "SIGSEGV");
        assert_eq!(signal_name(6), "SIGABRT");
        assert_eq!(signal_name(15), "SIGTERM");
        assert_eq!(signal_name(1), "SIGHUP");
        assert_eq!(signal_name(2), "SIGINT");
        assert_eq!(signal_name(4), "SIGILL");
        assert_eq!(signal_name(7), "SIGBUS");
        assert_eq!(signal_name(8), "SIGFPE");
        assert_eq!(signal_name(3), "signal 3");
        assert_eq!(signal_name(0), "signal 0");
        assert_eq!(signal_name(-1), "signal -1");
    }

    #[test]
    fn strip_ansi_cases() {
        assert_eq!(strip_ansi(""), "");
        assert_eq!(strip_ansi("plain"), "plain");
        assert_eq!(strip_ansi("\u{1b}[1;31mred\u{1b}[0m"), "red");
        assert_eq!(strip_ansi("a\u{1b}[2Kb"), "ab");
        assert_eq!(strip_ansi("ключ \u{1b}[32mзелёный\u{1b}[m"), "ключ зелёный");
        // an unfinished escape at the end swallows the rest but does not panic
        assert_eq!(strip_ansi("ok\u{1b}[12"), "ok");
    }

    #[test]
    fn shorten_cases() {
        assert_eq!(shorten(""), "");
        assert_eq!(shorten("short"), "short");
        assert_eq!(shorten("ERROR: boom"), "boom");
        assert_eq!(shorten("a\nb\nc"), "a");
        // path prefix is dropped only for .qml files
        assert_eq!(shorten("file:///x/y/Panel.qml:1:2: bad"), "Panel.qml:1:2: bad");
        assert_eq!(shorten("/usr/lib/libfoo.so: missing"), "/usr/lib/libfoo.so: missing");
    }

    #[test]
    fn shorten_truncates_with_ellipsis_at_140() {
        let s = shorten(&"ж".repeat(140));
        assert_eq!(s.chars().count(), 140);
        let s = shorten(&"ж".repeat(141));
        assert_eq!(s.chars().count(), 141);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn cgroup_matching_is_exact_per_path_component() {
        let cg = "0::/user.slice/user@1000.service/app.slice/kvarts-slot@panel.service";
        assert!(cgroup_has_slot(cg, "panel"));
        assert!(!cgroup_has_slot(cg, "pane"));
        assert!(!cgroup_has_slot(cg, "panel2"));
        assert!(!cgroup_has_slot("0::/kvarts-slot@panel.service.d/x", "panel"));
        assert!(!cgroup_has_slot("", "panel"));
        assert!(cgroup_has_slot("0::/a/kvarts-slot@panel.service\n", "panel"));
    }

    #[test]
    fn signature_empty_when_slot_missing() {
        assert_eq!(signature(&json!({}), "panel"), "");
        assert_eq!(signature(&json!({"slots": {"panel": "str"}}), "panel"), "");
        assert_eq!(signature(&Value::Null, "panel"), "");
    }

    #[test]
    fn signature_format_and_missing_fields() {
        let v = json!({"slots": {"panel": {"package": "kvarts", "file": "f.qml", "fallback_from": "x"}}});
        assert_eq!(signature(&v, "panel"), "kvarts|f.qml|x");
        let v = json!({"slots": {"panel": {}}});
        assert_eq!(signature(&v, "panel"), "||");
    }

    #[test]
    fn signature_sorted_and_deduped_regardless_of_screen_order() {
        let a = json!({"slots": {"p": {"package": "b"}}, "screens": {"X": {"values": {"slots": {"p": {"package": "a"}}}}}});
        let b = json!({"slots": {"p": {"package": "a"}}, "screens": {"X": {"values": {"slots": {"p": {"package": "b"}}}}}});
        assert_eq!(signature(&a, "p"), signature(&b, "p"));
        assert_eq!(signature(&a, "p"), "a||;b||");
    }

    #[test]
    fn signature_sees_fallback_changes() {
        let a = json!({"slots": {"p": {"package": "d", "fallback_from": ""}}});
        let b = json!({"slots": {"p": {"package": "d", "fallback_from": "broken"}}});
        assert_ne!(signature(&a, "p"), signature(&b, "p"));
    }

    #[test]
    fn signature_ignores_screens_without_the_slot() {
        let v = json!({"slots": {"p": {"package": "a"}}, "screens": {"X": {"values": {}}, "Y": 5}});
        assert_eq!(signature(&v, "p"), "a||");
    }
}
