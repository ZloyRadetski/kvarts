//! kvarts-sessiond — session actions for shell modules.
//! Shell -> `session.sock` (JSON lines) -> here -> systemd / logind. The only place that knows how
//! the session is ended or paused, so the UI never runs system commands itself.
mod awake;
mod dpms;
mod idle;
mod nightlight;
mod power;

use kvarts_proto::ConfigEvent;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::mpsc,
};
use anyhow::Result;
use kvarts_proto::{SessionCommand, SessionEvent};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{broadcast, Notify};

/// the command line behind each action
fn argv(c: SessionCommand) -> Vec<String> {
    argv_str(c).into_iter().map(String::from).collect()
}

fn argv_str(c: SessionCommand) -> Vec<&'static str> {
    match c {
        // logind tells the session's locker (if any) to lock
        SessionCommand::Lock => vec!["loginctl", "lock-session"],
        // Everything of the session is stopped, as at a power-off, and the login session ends with the compositor
        // (session/kvarts-session waits for it). Ending the login session first left KWin and the desktop running without
        // a screen, and the next login within seconds found them "already started" and froze.
        // graphical-session.target before the rest: one job that takes everything along, this daemon and its systemctl too
        SessionCommand::Logout => vec!["systemctl", "--user", "stop", "--no-block", "app-*.scope", "app-*.service", "graphical-session.target", "kvarts-kwin.service"],
        SessionCommand::Suspend => vec!["systemctl", "suspend"],
        SessionCommand::Hibernate => vec!["systemctl", "hibernate"],
        SessionCommand::Reboot => vec!["systemctl", "reboot"],
        SessionCommand::Poweroff => vec!["systemctl", "poweroff"],
        // handled by the timer or power policy, nothing to run
        SessionCommand::PoweroffIn { .. } | SessionCommand::CancelTimer | SessionCommand::Ask { .. } | SessionCommand::KeepAwake { .. } | SessionCommand::AllowSleep | SessionCommand::StayAwake { .. } | SessionCommand::PowerKey => vec![],
        // asks for the password in a window (the session's polkit agent), then reboots
        SessionCommand::Fortnite => vec!["pkexec", EAC_SETUP, "boot"],
    }
}

const EAC_SETUP: &str = "/usr/bin/eac-setup";

/// unlike the other actions this one can fail for a reason the user has to be told
async fn fortnite() {
    let _ = tokio::task::spawn_blocking(fortnite_blocking).await;
}

fn fortnite_blocking() {
    if !std::path::Path::new(EAC_SETUP).exists() {
        let why = tr("This system has no eac-setup: the Easy Anti-Cheat mode is set up on CachyOS.");
        return notify("Fortnite", &why);
    }
    let a = argv(SessionCommand::Fortnite);
    eprintln!("kvarts-sessiond: Fortnite");
    match Command::new(&a[0]).args(&a[1..]).output() {
        // 126: the password window was closed
        Ok(o) if o.status.success() || o.status.code() == Some(126) => {}
        Ok(o) => notify("Fortnite", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => notify("Fortnite", &format!("pkexec: {e}")),
    }
}

/// a timer this far in the past was slept through: the machine was not meant to go off the moment it wakes
const MISSED: u64 = 120;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Debug, PartialEq)]
enum Tick {
    Wait,
    Warn,
    Fire,
    Missed,
}

fn tick(at: u64, now: u64, warned: bool) -> Tick {
    if now >= at.saturating_add(MISSED) {
        Tick::Missed
    } else if now >= at {
        Tick::Fire
    } else if !warned && at - now <= 60 {
        Tick::Warn
    } else {
        Tick::Wait
    }
}

/// the timer outlives a restart of this daemon (not a reboot: the runtime folder goes with it)
fn timer_file() -> PathBuf {
    kvarts_ipc::runtime_dir().join("poweroff-at")
}

#[derive(Default)]
struct Timer {
    at: Option<u64>,
    warned: bool,
}

fn set_timer(t: &Mutex<Timer>, wake: &Notify, changed: &dyn Fn(), at: Option<u64>) {
    *t.lock().unwrap() = Timer { at, warned: false };
    let _ = match at {
        Some(at) => write_private(&timer_file(), at.to_string().as_bytes()),
        None => std::fs::remove_file(timer_file()),
    };
    wake.notify_one();
    changed();
}

/// whole or not at all, readable by the user only
fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let tmp = path.with_extension("tmp");
    let r = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(data)?;
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// the user's language, if configd wrote a catalog (cached by mtime so multiple lookups don't re-parse JSON)
fn tr(s: &str) -> String {
    static CACHE: Mutex<Option<(std::time::SystemTime, HashMap<String, String>)>> = Mutex::new(None);
    let path = kvarts_ipc::runtime_dir().join("i18n.json");
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match mtime {
        Some(mt) => {
            if cache.as_ref().is_none_or(|(t, _)| *t != mt) {
                let map = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .and_then(|v| v.get("messages").and_then(|m| serde_json::from_value::<HashMap<String, String>>(m.clone()).ok()))
                    .unwrap_or_default();
                *cache = Some((mt, map));
            }
            cache.as_ref().and_then(|(_, m)| m.get(s)).cloned().unwrap_or_else(|| s.to_string())
        }
        None => s.to_string(),
    }
}

fn notify(title: &str, body: &str) {
    let _ = Command::new("busctl")
        .args(["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "Kvarts", "0", "system-shutdown", title, body, "0", "0", "30000"])
        .status();
}

/// a word about the shutdown timer
struct Word {
    title: String,
    body: String,
    /// shown even in Do Not Disturb, and stays
    urgent: bool,
    /// with the button that cancels the timer
    cancel: bool,
}

/// One notification about the timer, each word in the place of the last one; none takes it away.
/// Its button calls `cancel`.
async fn timer_words(mut words: mpsc::UnboundedReceiver<Option<Word>>, cancel: Arc<dyn Fn() + Send + Sync>) {
    const NAME: &str = "org.freedesktop.Notifications";
    let bus = async {
        let c = zbus::Connection::session().await?;
        let p = zbus::Proxy::new(&c, NAME, "/org/freedesktop/Notifications", NAME).await?;
        let acted = p.receive_signal("ActionInvoked").await?;
        zbus::Result::Ok((p, acted))
    };
    let (proxy, mut acted) = match bus.await {
        Ok(x) => x,
        Err(e) => return eprintln!("kvarts-sessiond: no notifications about the timer: {e}"),
    };
    let mut id = 0u32;
    loop {
        tokio::select! {
            w = words.recv() => match w {
                None => break,
                Some(None) if id != 0 => {
                    let _: zbus::Result<()> = proxy.call("CloseNotification", &(id,)).await;
                    id = 0;
                }
                Some(None) => {}
                Some(Some(w)) => {
                    let label = tr("Cancel the timer");
                    let actions: Vec<&str> = if w.cancel { vec!["cancel", &label] } else { vec![] };
                    let hints = HashMap::from([("urgency", zbus::zvariant::Value::U8(if w.urgent { 2 } else { 1 }))]);
                    let timeout: i32 = if w.urgent { 0 } else { 30000 };
                    match proxy.call("Notify", &("Kvarts", id, "system-shutdown", &w.title, &w.body, actions, hints, timeout)).await {
                        Ok(n) => id = n,
                        Err(e) => eprintln!("kvarts-sessiond: notification: {e}"),
                    }
                }
            },
            Some(s) = acted.next() => {
                if s.body().deserialize::<(u32, String)>().is_ok_and(|(n, key)| n == id && key == "cancel") {
                    cancel();
                }
            }
        }
    }
}

/// "1 h 30 min" in the user's language
fn left(seconds: u64) -> String {
    let (h, m) = (seconds / 3600, (seconds % 3600).div_ceil(60));
    if h > 0 {
        tr("{h} h {m} min").replace("{h}", &h.to_string()).replace("{m}", &m.to_string())
    } else {
        tr("{m} min").replace("{m}", &m.max(1).to_string())
    }
}

fn set_word(seconds: u64) -> Word {
    Word { title: tr("Shutdown timer set"), body: format!("{} {}", tr("The computer will shut down in"), left(seconds)), urgent: false, cancel: true }
}

fn soon_word() -> Word {
    Word { title: tr("Shutting down in a minute"), body: tr("Open the launcher to cancel the timer."), urgent: true, cancel: true }
}

fn cancelled_word() -> Word {
    Word { title: tr("Shutdown timer cancelled"), body: String::new(), urgent: false, cancel: false }
}

fn run(c: SessionCommand) {
    let a = argv(c.clone());
    eprintln!("kvarts-sessiond: {c:?}");
    match Command::new(&a[0]).args(&a[1..]).spawn() {
        // reap it in the background, we do not wait for the answer
        Ok(mut ch) => { std::thread::spawn(move || { let _ = ch.wait(); }); }
        Err(e) => eprintln!("kvarts-sessiond: {}: {e}", a[0]),
    }
}

/// keeping awake is a smaller right than shutting down
fn needs(c: &SessionCommand) -> Option<&'static str> {
    match c {
        SessionCommand::KeepAwake { .. } | SessionCommand::AllowSleep | SessionCommand::StayAwake { .. } => Some("idle.inhibit"),
        _ => Some("session"),
    }
}

fn screen(on: bool) {
    std::thread::spawn(move || {
        if let Err(e) = dpms::set(on) {
            eprintln!("kvarts-sessiond: dpms: {e}");
        }
    });
}

/// does logind hold a program's lock against sleeping when idle (`systemd-inhibit --what=sleep|idle`)?
fn logind_blocks() -> bool {
    let out = std::process::Command::new("busctl")
        .args(["get-property", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "BlockInhibited"])
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).split(['"', ':']).any(|w| w == "idle" || w == "sleep"))
}

/// follow the settings, arm the idle timers, carry them out
async fn watch_idle(holders: awake::Shared, mut awake_changed: mpsc::UnboundedReceiver<()>, shared_policy: power::SharedPolicy) {
    let (tx, mut events) = mpsc::unbounded_channel();
    let Some(mut idle) = idle::Idle::connect(tx) else {
        eprintln!("kvarts-sessiond: no idle notifications from the compositor: the power settings do nothing");
        return;
    };
    let (ctx, mut config) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        loop {
            if let Ok(s) = tokio::net::UnixStream::connect(kvarts_ipc::runtime_dir().join("config.sock")).await {
                let mut lines = BufReader::new(s).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    let _ = ctx.send(l);
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let supply = std::path::Path::new("/sys/class/power_supply");
    let acpi_lid = std::path::Path::new("/proc/acpi/button/lid");
    let mut rules = vec![];
    let mut held = None;
    let mut night = nightlight::Tracker::default();
    let mut inhibitors = power::Inhibitors::default();
    let mut dimmer = power::Dimmer::default();
    let mut monitor = power::Monitor::default();
    let mut night_tick = tokio::time::interval(Duration::from_secs(30));
    night_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut power_tick = tokio::time::interval(Duration::from_secs(5));
    power_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            Some(l) = config.recv() => {
                let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str::<ConfigEvent>(&l) else { continue };
                night.update(&values);
                let pol = power::Policy::from_snapshot(&values);
                *shared_policy.lock().unwrap() = pol.clone();
                let has_bat = idle::battery(supply).0;
                inhibitors.sync(&pol, has_bat).await;
                let new = idle::rules(&values, has_bat);
                if new != rules {
                    rules = new;
                    idle.arm(&rules);
                }
            }
            _ = night_tick.tick(), if night.needs_tick() => {
                night.tick();
            }
            _ = power_tick.tick() => {
                let pol = shared_policy.lock().unwrap().clone();
                monitor.poll(&pol, supply, acpi_lid);
            }
            Some(()) = awake_changed.recv() => {
                let now = holders.lock().unwrap().held();
                if now != held {
                    held = now;
                    idle.arm(&rules);
                }
            }
            Some(e) = events.recv() => match e {
                idle::Event::Idle(r) if idle::applies(r, idle::battery(supply).1, held) => match r.stage {
                    stage if { eprintln!("kvarts-sessiond: {} min without input: {stage:?}", r.minutes); false } => {}
                    idle::Stage::Dim => dimmer.dim(),
                    idle::Stage::ScreenOff => screen(false),
                    idle::Stage::Lock => run(SessionCommand::Lock),
                    // held back by logind: try again after the same time without input
                    idle::Stage::Suspend if logind_blocks() => idle.arm(&rules),
                    idle::Stage::Suspend => run(SessionCommand::Suspend),
                },
                idle::Event::Resumed(r) if r.stage == idle::Stage::Dim => dimmer.restore(),
                // KWin wakes the screen on input by itself; this is for a resume it did not see
                idle::Event::Resumed(r) if r.stage == idle::Stage::ScreenOff => {
                    dimmer.restore();
                    screen(true);
                }
                _ => {}
            },
            else => break,
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (events, _) = broadcast::channel::<SessionEvent>(8);
    let saved = std::fs::read_to_string(timer_file()).ok().and_then(|s| s.trim().parse().ok());
    let timer = Arc::new(Mutex::new(Timer { at: saved, warned: false }));
    let holders = awake::Shared::default();
    let (t, h) = (timer.clone(), holders.clone());
    let snapshot: kvarts_ipc::Snapshot<SessionEvent> =
        Arc::new(move || {
            let poweroff_at = t.lock().unwrap().at;
            let h = h.lock().unwrap();
            SessionEvent::Snapshot { poweroff_at, awake: h.held(), stay: h.stay }
        });
    // who holds sleep back changed: tell the shell, and start the timers over
    let (awake_tx, awake_rx) = mpsc::unbounded_channel::<()>();
    let (ev, snap) = (events.clone(), snapshot.clone());
    let changed: awake::Changed = Arc::new(move || {
        let _ = ev.send(snap());
        let _ = awake_tx.send(());
    });
    let (h, c) = (holders.clone(), changed.clone());
    tokio::spawn(async move {
        if let Err(e) = awake::serve(h, c).await {
            eprintln!("kvarts-sessiond: programs cannot ask to stay awake: {e}");
        }
    });
    let shared_policy: power::SharedPolicy = Arc::new(Mutex::new(power::Policy::default()));
    tokio::spawn(watch_idle(holders.clone(), awake_rx, shared_policy.clone()));
    let wake = Arc::new(Notify::new());
    let (t, ch, w) = (timer.clone(), changed.clone(), wake.clone());
    let (h, c2) = (holders.clone(), changed.clone());
    let (words, said) = mpsc::unbounded_channel::<Option<Word>>();
    let cancel: Arc<dyn Fn() + Send + Sync> = {
        let (t, ch, w, words) = (timer.clone(), changed.clone(), wake.clone(), words.clone());
        Arc::new(move || {
            set_timer(&t, &w, &*ch, None);
            let _ = words.send(Some(cancelled_word()));
        })
    };
    tokio::spawn(timer_words(said, cancel.clone()));
    let (ev, say) = (events.clone(), words.clone());
    let on_cmd: kvarts_ipc::OnCommandClient<SessionCommand> = Arc::new(move |c, client| match c {
        SessionCommand::KeepAwake { what, reason } => {
            eprintln!("kvarts-sessiond: kept awake ({what:?}): {reason:?}");
            h.lock().unwrap().set(client, Some(what));
            c2();
        }
        SessionCommand::AllowSleep => {
            h.lock().unwrap().set(client, None);
            c2();
        }
        SessionCommand::StayAwake { what } => {
            h.lock().unwrap().stay = what;
            c2();
        }
        SessionCommand::PoweroffIn { seconds } => {
            let s = seconds.clamp(1, 7 * 86400);
            set_timer(&t, &w, &*ch, Some(now() + s));
            let _ = say.send(Some(set_word(s)));
        }
        SessionCommand::CancelTimer => cancel(),
        // only for the three that end the session: the others are done at once
        SessionCommand::Ask { what } => {
            if ["logout", "reboot", "poweroff"].contains(&what.as_str()) {
                let _ = ev.send(SessionEvent::Ask { what });
            }
        }
        SessionCommand::Fortnite => {
            tokio::spawn(fortnite());
        }
        SessionCommand::PowerKey => {
            let act = shared_policy.lock().unwrap().button.clone();
            power::execute_action(&act);
        }
        c => run(c),
    });
    let (t, ch, w) = (timer.clone(), changed.clone(), wake.clone());
    tokio::spawn(async move {
        loop {
            let (at, warned) = {
                let g = t.lock().unwrap();
                (g.at, g.warned)
            };
            let Some(at) = at else {
                // no timer: nothing to do until one is set
                w.notified().await;
                continue;
            };
            let n = now();
            match tick(at, n, warned) {
                Tick::Warn => {
                    t.lock().unwrap().warned = true;
                    let _ = words.send(Some(soon_word()));
                }
                Tick::Fire => {
                    set_timer(&t, &w, &*ch, None);
                    run(SessionCommand::Poweroff);
                }
                Tick::Missed => {
                    set_timer(&t, &w, &*ch, None);
                    let _ = words.send(None);
                }
                Tick::Wait => {
                    // sleep until the warning or the end; at most a minute at a time, because the sleep clock
                    // stops while the machine is suspended and the wall clock is the one that counts
                    let target = if !warned && at > n + 60 { at - 60 - n } else { at - n };
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(target.clamp(1, 60))) => {}
                        _ = w.notified() => {}
                    }
                }
            }
        }
    });
    let on_gone: kvarts_ipc::OnGone = Arc::new(move |client| {
        holders.lock().unwrap().set(client, None);
        changed();
    });
    tokio::select! {
        r = kvarts_ipc::serve_sessions("session", events, snapshot, on_cmd, on_gone, kvarts_ipc::Guard { command: needs, event: |e, _| Some(e) }) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_warns_fires_and_is_dropped_after_sleep() {
        assert_eq!(tick(1000, 100, false), Tick::Wait);
        assert_eq!(tick(1000, 950, false), Tick::Warn);
        assert_eq!(tick(1000, 950, true), Tick::Wait);
        assert_eq!(tick(1000, 1001, true), Tick::Fire);
        assert_eq!(tick(1000, 5000, true), Tick::Missed);
    }

    #[test]
    fn logout_ends_the_compositor_and_not_only_the_login_session() {
        let a = argv_str(SessionCommand::Logout);
        assert!(a.starts_with(&["systemctl", "--user", "stop", "--no-block"]) && a.contains(&"kvarts-kwin.service"), "{a:?}");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn tick_exact_boundaries() {
        assert_eq!(tick(1000, 940, false), Tick::Warn); // exactly 60 s ahead
        assert_eq!(tick(1000, 939, false), Tick::Wait);
        assert_eq!(tick(1000, 999, false), Tick::Warn);
        assert_eq!(tick(1000, 1000, false), Tick::Fire);
        assert_eq!(tick(1000, 1000, true), Tick::Fire);
        assert_eq!(tick(1000, 1000 + MISSED - 1, true), Tick::Fire);
        assert_eq!(tick(1000, 1000 + MISSED, true), Tick::Missed);
        assert_eq!(tick(1000, 1000 + MISSED, false), Tick::Missed);
    }

    #[test]
    fn tick_warned_never_warns_again() {
        for now in 900..1000 {
            assert_ne!(tick(1000, now, true), Tick::Warn);
        }
    }

    #[test]
    fn tick_with_timer_at_zero_does_not_underflow() {
        assert_eq!(tick(0, 0, false), Tick::Fire);
        assert_eq!(tick(0, 10_000, false), Tick::Missed);
    }

    // latent bug: `at + MISSED` overflows (panics in debug) for a timer within 120 of u64::MAX, e.g. a corrupt
    // poweroff-at file. PoweroffIn is clamped to 7 days, so only reachable via the file. Fix: saturating_add.
    #[test]
    fn tick_near_u64_max_does_not_overflow() {
        // at + MISSED overflows: must not panic in debug builds
        let _ = tick(u64::MAX - 10, 5, false);
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now() > 1_577_836_800);
    }

    #[test]
    fn argv_simple_actions() {
        assert_eq!(argv_str(SessionCommand::Lock), ["loginctl", "lock-session"]);
        assert_eq!(argv_str(SessionCommand::Suspend), ["systemctl", "suspend"]);
        assert_eq!(argv_str(SessionCommand::Hibernate), ["systemctl", "hibernate"]);
        assert_eq!(argv_str(SessionCommand::Reboot), ["systemctl", "reboot"]);
        assert_eq!(argv_str(SessionCommand::Poweroff), ["systemctl", "poweroff"]);
        assert_eq!(argv_str(SessionCommand::Fortnite), ["pkexec", EAC_SETUP, "boot"]);
    }

    #[test]
    fn timer_commands_run_nothing() {
        assert!(argv_str(SessionCommand::PoweroffIn { seconds: 60 }).is_empty());
        assert!(argv_str(SessionCommand::CancelTimer).is_empty());
    }

    #[test]
    fn argv_owned_matches_str_version_for_non_logout() {
        assert_eq!(argv(SessionCommand::Reboot), ["systemctl", "reboot"]);
    }

    #[test]
    fn write_private_is_atomic_and_0600() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("kvarts-sd-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("poweroff-at");
        write_private(&f, b"123").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"123");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        // overwrite with shorter data leaves no remnants
        write_private(&f, b"9").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"9");
        assert!(!f.with_extension("tmp").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn write_private_failure_leaves_no_tmp() {
        let f = std::path::Path::new("/nonexistent-kvarts-dir/x");
        assert!(write_private(f, b"1").is_err());
        assert!(!f.with_extension("tmp").exists());
    }

    #[test]
    fn session_command_json_shapes() {
        assert_eq!(serde_json::to_string(&SessionCommand::PoweroffIn { seconds: 5 }).unwrap(), r#"{"cmd":"poweroff_in","seconds":5}"#);
        assert_eq!(serde_json::from_str::<SessionCommand>(r#"{"cmd":"cancel_timer"}"#).unwrap(), SessionCommand::CancelTimer);
        assert!(serde_json::from_str::<SessionCommand>(r#"{"cmd":"rm_rf"}"#).is_err());
    }

    #[test]
    fn timer_default_is_unset() {
        let t = Timer::default();
        assert_eq!((t.at, t.warned), (None, false));
    }
}
