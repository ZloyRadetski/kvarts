//! Windows left out of screen shares, recordings and screenshots: they are simply not in the picture.
//!
//! KWin does the hiding (`Window::excludeFromCapture`, with the window's dialogs and menus). "Always for this program"
//! is a KWin window rule: it works before the first frame and without this daemon. The rule is only the starting value,
//! so one window can still be shown or hidden by hand. What the rule cannot reach is done here: windows already open
//! when the list changes, and windows that say late whose they are.
//! What is seen in the window's place (nothing, a black or a blurred shape) is drawn by our effect `kwin/veil`, which
//! reads `veil.json` from here. KWin's hiding stays on under it, so without the effect there is nothing to see.
//! Not covered: a program sharing that very window (KWin shows it, the picker warns), and X11 programs reading each other.

use crate::Shared;
use kvarts_proto::{Command, ConfigEvent, Event, Look, Window};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    process::Command as Process,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, BufReader};

/// desktop ids and window classes of the password managers, lower case
const VAULTS: &[&str] = &[
    "org.keepassxc.keepassxc", "keepassxc", "org.keepass.keepass", "keepass2",
    "com.bitwarden.desktop", "bitwarden",
    "1password", "com.onepassword.onepassword",
    "proton-pass", "proton pass", "me.proton.pass",
    "enpass", "io.enpass.enpass",
    "org.gnome.seahorse.application", "org.gnome.seahorse", "seahorse",
];

const RULE: &str = "kvarts-hidden";

#[derive(Debug, Clone, PartialEq)]
struct Lists { apps: BTreeSet<String>, vaults: BTreeSet<String>, notifications: bool, look: Look, looks: BTreeMap<String, Look> }

/// what the effect reads. It decides by itself, before the first frame of a window, so it gets the rules, not a list of windows
#[derive(Default, Serialize, Deserialize)]
struct Veil { look: Look, apps: BTreeMap<String, Look>, #[serde(default)] windows: BTreeMap<String, Look> }

/// looks chosen for single windows; after a restart they come back from the file
static CHOSEN: LazyLock<Mutex<BTreeMap<String, Look>>> = LazyLock::new(|| Mutex::new(
    std::fs::read_to_string(veil_file()).ok().and_then(|s| serde_json::from_str::<Veil>(&s).ok()).unwrap_or_default().windows));

fn veil_file() -> std::path::PathBuf { kvarts_ipc::runtime_dir().join("veil.json") }

/// until the settings arrive: what they say when the user changed nothing
static LISTS: LazyLock<Mutex<Arc<Lists>>> = LazyLock::new(|| Mutex::new(Arc::new(Lists::read(&Value::Null, &|_| None))));

fn lists() -> Arc<Lists> { Arc::clone(&LISTS.lock().unwrap_or_else(|e| e.into_inner())) }

fn low(app: &str) -> String { app.trim().trim_end_matches(".desktop").to_lowercase() }

impl Lists {
    /// `class`: the window class a desktop file names, when it differs from its id
    fn read(values: &Value, class: &dyn Fn(&str) -> Option<String>) -> Lists {
        let p = &values["privacy"];
        let names = |key: &str| -> BTreeSet<String> {
            p[key].as_array().into_iter().flatten().filter_map(Value::as_str)
                .flat_map(|a| [Some(low(a)), class(a.trim_end_matches(".desktop")).map(|c| low(&c))])
                .flatten().filter(|a| !a.is_empty()).collect()
        };
        let shown = names("shown_apps");
        let vaults = if p["password_managers"].as_bool().unwrap_or(true) { VAULTS.iter().map(|v| v.to_string()).filter(|v| !shown.contains(v)).collect() } else { BTreeSet::new() };
        // a program on two lists gets the look that shows less
        let looks = [("blurred_apps", Look::Blur), ("black_apps", Look::Black), ("absent_apps", Look::Absent)].into_iter()
            .flat_map(|(key, look)| names(key).into_iter().map(move |a| (a, look))).collect();
        let look = serde_json::from_value(p["hidden_look"].clone()).unwrap_or_default();
        Lists { apps: names("hidden_apps"), vaults, notifications: p["hide_notifications"].as_bool().unwrap_or(true), look, looks }
    }

    /// the same order as in the effect: the window, its program, the default
    fn look(&self, w: &Window, chosen: &BTreeMap<String, Look>) -> Look {
        chosen.get(&w.id).or_else(|| self.looks.get(&low(&w.app))).or_else(|| self.looks.get(&low(&w.wm_class))).copied().unwrap_or(self.look)
    }

    /// which list hides this window
    fn by(&self, w: &Window) -> Option<&'static str> {
        let mine = [low(&w.app), low(&w.wm_class)];
        if mine.iter().any(|n| self.apps.contains(n)) { Some("app") }
        else if mine.iter().any(|n| self.vaults.contains(n)) { Some("vault") }
        else { None }
    }

    /// the window classes as the rule's regular expression, "" = nothing to hide
    fn pattern(&self) -> String {
        let all: Vec<String> = self.apps.union(&self.vaults).map(|a| escape(a)).collect();
        if all.is_empty() { String::new() } else { format!("(?i)^({})$", all.join("|")) }
    }
}

/// names come from the settings and must not become part of the expression
fn escape(s: &str) -> String {
    s.chars().flat_map(|c| (!c.is_alphanumeric() && !matches!(c, '_' | '-' | ' ')).then_some('\\').into_iter().chain([c])).collect()
}

/// KWin says only that a window is hidden; `hidden` becomes who did it. `before`: the window as it was known.
/// Returns whether it has to be hidden now: it turned out only now to belong to a listed program.
pub fn judge(w: &mut Window, before: Option<&Window>) -> bool {
    let l = lists();
    let by = l.by(w);
    w.look = None;
    if !w.hidden.is_empty() {
        let chosen = CHOSEN.lock().unwrap_or_else(|e| e.into_inner());
        w.look = Some(l.look(w, &chosen));
        w.hidden = by.unwrap_or("window").into();
        return false;
    }
    by.is_some() && before.is_none_or(|b| b.app != w.app || b.wm_class != w.wm_class)
}

pub fn send(sh: &Shared, ids: Vec<String>, on: bool) {
    if !ids.is_empty() { queue(sh, &Command::Hide { ids, on, look: None }); }
}

fn chosen() -> BTreeMap<String, Look> { CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone() }

/// Tells the effect how hidden windows look. Returns when it knows.
fn tell_effect(sh: &Shared) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let l = lists();
    let open: BTreeSet<String> = sh.state.lock().unwrap().windows.iter().map(|w| w.id.clone()).collect();
    let mut windows = chosen();
    if !open.is_empty() { windows.retain(|id, _| open.contains(id)); }
    let Ok(text) = serde_json::to_string(&Veil { look: l.look, apps: l.looks.clone(), windows }) else { return };
    if std::fs::read_to_string(veil_file()).is_ok_and(|now| now == text) { return }
    if let Err(e) = kvarts_config::store::write_atomic(&veil_file(), &text) { eprintln!("kvarts-wmd: veil.json: {e:#}"); }
    let _ = Process::new("busctl").args(["--user", "--timeout=5", "call", "org.kde.KWin", "/Effects", "org.kde.kwin.Effects", "reconfigureEffect", "s", "kvartsveil"])
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// The user hides windows and says what is to be seen instead. The effect learns it first: a window that should be
/// absent must not flash as a blurred one.
pub fn hide_as(sh: Arc<Shared>, ids: Vec<String>, look: Look) {
    tokio::task::spawn_blocking(move || {
        // ids come from a socket client: only windows we know
        let ids: Vec<String> = { let st = sh.state.lock().unwrap(); ids.into_iter().filter(|id| st.windows.iter().any(|w| &w.id == id)).collect() };
        CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).extend(ids.iter().map(|id| (id.clone(), look)));
        tell_effect(&sh);
        relook(&sh);
        send(&sh, ids, true);
    });
}

/// passes on the looks that changed
fn relook(sh: &Shared) {
    let (l, chosen) = (lists(), chosen());
    let mut st = sh.state.lock().unwrap();
    for w in st.windows.iter_mut().filter(|w| !w.hidden.is_empty()) {
        let look = Some(l.look(w, &chosen));
        if w.look != look {
            w.look = look;
            let _ = sh.events.send(Event::Upsert { window: w.clone() });
        }
    }
}

/// what the script has to know after it (re)started
pub fn greet(sh: &Shared) { queue(sh, &Command::HideNotifications { on: lists().notifications }); }

fn queue(sh: &Shared, c: &Command) {
    let Ok(json) = serde_json::to_string(c) else { return };
    if sh.cmd_tx.try_send(json.into()).is_err() { eprintln!("kvarts-wmd: command queue full, a window was not hidden"); }
}

fn kread(group: &str, key: &str) -> String {
    let out = Process::new("kreadconfig6").args(["--file", "kwinrulesrc", "--group", group, "--key", key]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string()).unwrap_or_default()
}

fn kwrite(group: &str, key: &str, value: Option<&str>) -> bool {
    let mut p = Process::new("kwriteconfig6");
    p.args(["--file", "kwinrulesrc", "--group", group, "--key", key]);
    match value { Some(v) => p.args(["--", v]), None => p.arg("--delete") };
    p.status().is_ok_and(|s| s.success())
}

/// the order of the rules with ours in it or not
fn order(now: &str, on: bool) -> String {
    now.split(',').filter(|r| !r.is_empty() && *r != RULE).chain(on.then_some(RULE)).collect::<Vec<_>>().join(",")
}

/// Writes the rule when it differs; true = it did. The user's other rules are left as they are.
fn write_rule(pattern: &str) -> bool {
    let mut now = kread("General", "Order");
    if now.is_empty() { now = kread("General", "rules") }
    let listed = now.split(',').any(|r| r == RULE);
    let on = !pattern.is_empty();
    if listed == on && (!on || (kread(RULE, "wmclass") == pattern && kread(RULE, "excludefromcapturerule") == "3")) { return false }
    // 3 = "apply initially": a window can be shown or hidden by hand after that
    let keys = [("Description", "Kvarts: hidden from screen sharing"), ("wmclass", pattern), ("wmclassmatch", "3"), ("excludefromcapture", "true"), ("excludefromcapturerule", "3")];
    let mut ok = keys.iter().all(|(k, v)| kwrite(RULE, k, on.then_some(v)));
    let order = order(&now, on);
    let n = order.split(',').filter(|r| !r.is_empty()).count().to_string();
    for (k, v) in [("Order", &order), ("rules", &order), ("count", &n)] { ok &= kwrite("General", k, Some(v)); }
    if !ok { eprintln!("kvarts-wmd: the KWin rule that hides programs from screen sharing was not written"); }
    let _ = Process::new("busctl").args(["--user", "call", "org.kde.KWin", "/KWin", "org.kde.KWin", "reconfigure"]).stdout(std::process::Stdio::null()).status();
    true
}

/// `first`: the daemon has just started, and what the user chose by hand before that stays
fn apply(sh: &Shared, new: Lists, first: bool) {
    let written = std::env::var_os("KVARTS_NO_APPLY").is_none() && write_rule(&new.pattern());
    let old = std::mem::replace(&mut *LISTS.lock().unwrap_or_else(|e| e.into_inner()), Arc::new(new.clone()));
    if first || old.notifications != new.notifications { greet(sh); }
    tell_effect(sh);
    relook(sh);
    let (mut hide, mut show) = (vec![], vec![]);
    {
        let mut st = sh.state.lock().unwrap();
        for w in &mut st.windows {
            let (was, now) = (old.by(w), new.by(w));
            if now.is_some() && w.hidden.is_empty() && (was.is_none() || first && written) { hide.push(w.id.clone()); }
            if now.is_none() && was.is_some() && !w.hidden.is_empty() && !first { show.push(w.id.clone()); }
            let by = now.unwrap_or("window");
            if !w.hidden.is_empty() && w.hidden != by {
                w.hidden = by.into();
                let _ = sh.events.send(Event::Upsert { window: w.clone() });
            }
        }
    }
    send(sh, hide, true);
    send(sh, show, false);
}

fn class_of(id: &str) -> Option<String> {
    kvarts_config::desktop::entry(id, "").map(|e| e.wm_class).filter(|c| !c.is_empty())
}

/// follows the settings: `kvarts-configd` sends them all after every change
pub fn start(sh: Arc<Shared>) {
    tokio::spawn(async move {
        let mut last: Option<Lists> = None;
        loop {
            if let Ok(s) = tokio::net::UnixStream::connect(kvarts_ipc::runtime_dir().join("config.sock")).await {
                let mut lines = BufReader::new(s).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str(&line) else { continue };
                    crate::snow::feed(&values);
                    crate::reopen::feed(&values);
                    let (sh, before) = (sh.clone(), last.take());
                    last = tokio::task::spawn_blocking(move || {
                        let new = Lists::read(&values, &class_of);
                        if before.as_ref() != Some(&new) { apply(&sh, new.clone(), before.is_none()); }
                        new
                    }).await.ok();
                }
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(app: &str, class: &str) -> Window { Window { id: "a".into(), app: app.into(), wm_class: class.into(), ..Default::default() } }

    #[test]
    fn password_managers_are_hidden_from_the_start_and_messengers_are_not() {
        let l = Lists::read(&Value::Null, &|_| None);
        assert_eq!(l.by(&win("org.keepassxc.KeePassXC", "keepassxc")), Some("vault"));
        assert_eq!(l.by(&win("", "Bitwarden")), Some("vault"));
        assert_eq!(l.by(&win("discord", "discord")), None);
        assert_eq!(l.by(&win("", "")), None);
        assert!(l.notifications);
    }

    #[test]
    fn the_users_lists_win() {
        let v = json!({"privacy": {"hidden_apps": ["discord.desktop", "org.telegram.desktop"], "shown_apps": ["Bitwarden"]}});
        let l = Lists::read(&v, &|a| (a == "org.telegram.desktop" || a == "org.telegram").then(|| "TelegramDesktop".to_string()));
        assert_eq!(l.by(&win("discord", "Discord")), Some("app"));
        assert_eq!(l.by(&win("x", "TelegramDesktop")), Some("app"));
        assert_eq!(l.by(&win("bitwarden", "Bitwarden")), None);
        assert_eq!(l.by(&win("keepassxc", "")), Some("vault"));
        let off = Lists::read(&json!({"privacy": {"password_managers": false}}), &|_| None);
        assert_eq!((off.by(&win("keepassxc", "")), off.pattern()), (None, String::new()));
    }

    #[test]
    fn a_name_cannot_change_the_expression() {
        let l = Lists::read(&json!({"privacy": {"hidden_apps": [".*", "a|b", ""], "password_managers": false}}), &|_| None);
        assert_eq!(l.pattern(), r"(?i)^(\.\*|a\|b)$");
    }

    #[test]
    fn other_rules_keep_their_place() {
        assert_eq!(order("one,kvarts-hidden,two", true), "one,two,kvarts-hidden");
        assert_eq!(order("one,kvarts-hidden", false), "one");
        assert_eq!(order("", true), RULE);
    }

    #[test]
    fn a_window_is_hidden_once_and_the_users_choice_stays() {
        let mut w = win("keepassxc", "keepassxc");
        assert!(judge(&mut w, None), "opened without the rule");
        let before = w.clone();
        assert!(!judge(&mut w, Some(&before)), "shown by hand: left alone");
        assert!(judge(&mut w, Some(&win("", ""))), "said late whose it is");
        w.hidden = "window".into();
        assert!(!judge(&mut w, None) && w.hidden == "vault");
        let mut other = Window { hidden: "window".into(), ..win("discord", "discord") };
        judge(&mut other, None);
        assert_eq!(other.hidden, "window");
    }

    #[test]
    fn the_nearest_choice_of_a_look_wins_and_the_doubtful_one_shows_less() {
        assert_eq!(Lists::read(&Value::Null, &|_| None).look(&win("a", ""), &BTreeMap::new()), Look::Absent);
        let v = json!({"privacy": {"hidden_look": "blur", "black_apps": ["discord.desktop", "both"], "blurred_apps": ["both"], "absent_apps": ["x"]}});
        let l = Lists::read(&v, &|_| None);
        let look = |app: &str, class: &str| l.look(&win(app, class), &BTreeMap::new());
        assert_eq!((look("discord", ""), look("both", ""), look("", "X"), look("other", "")), (Look::Black, Look::Black, Look::Absent, Look::Blur));
        assert_eq!(l.look(&win("discord", ""), &BTreeMap::from([("a".into(), Look::Absent)])), Look::Absent);
        assert_eq!(Lists::read(&json!({"privacy": {"hidden_look": "nonsense"}}), &|_| None).look, Look::Absent);
    }

    /// needs kwriteconfig6 and an own config folder: XDG_CONFIG_HOME=/tmp/x cargo test -p kvarts-wmd rule_file -- --ignored
    #[test]
    #[ignore]
    fn rule_file_is_written_once_and_taken_away() {
        assert!(std::env::var("XDG_CONFIG_HOME").is_ok_and(|d| d.starts_with("/tmp/")), "not in the user's own folder");
        kwrite("General", "Order", Some("mine"));
        let l = Lists::read(&json!({"privacy": {"hidden_apps": ["org.kde.kcalc"]}}), &|_| None);
        assert!(write_rule(&l.pattern()) && !write_rule(&l.pattern()));
        assert_eq!((kread("General", "Order"), kread("General", "count"), kread(RULE, "wmclass")), (format!("mine,{RULE}"), "2".into(), l.pattern()));
        if std::env::var_os("KEEP").is_some() { return }
        assert!(write_rule("") && !write_rule(""));
        assert_eq!((kread("General", "Order"), kread("General", "count"), kread(RULE, "wmclass")), ("mine".into(), "1".into(), String::new()));
    }
}
