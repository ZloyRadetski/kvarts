//! Global shortcuts from the settings (`keys.*`): applied to KGlobalAccel when they change or KWin restarts,
//! and answered here: the shell's own actions become `Shortcut` events, the user's commands are started.

use crate::Shared;
use anyhow::Result;
use kvarts_config::schema::{Kind, Registry};
use kvarts_config::store::Store;
use kvarts_keys::{Action, OWN, Wanted, accel::{Accel, Listed}};
use kvarts_proto::{Event, ShortcutGroup, ShortcutItem};
use std::collections::{BTreeSet, HashMap};
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex};
use std::time::Duration;

/// registered by the KWin script of earlier versions; their entries would keep the keys taken
const OLD: &[&str] = &[
    "Kvarts: Launcher", "Kvarts: Launcher (Super)", "Kvarts: Launcher (Alt+F1)", "Kvarts: Session menu",
    "Kvarts: Volume Up", "Kvarts: Volume Down", "Kvarts: Volume Mute", "Kvarts: Media Play", "Kvarts: Media Next",
    "Kvarts: Media Previous",
];

/// Showing the desktop is our own action. KWin's mode hides the taskbar and the shell's other windows (each part of the
/// shell is a program of its own, so none of them counts as the desktop's) and ends at the first notification, so the
/// KWin script minimizes the windows instead.
const SHOW_DESKTOP: &str = "show_desktop";
const SHOW_DESKTOP_KEY: &str = "keys.show_desktop";

/// our one action whose default key another program is likely to have already
const TERMINAL: &str = "terminal";

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// shortcut name (under `kvarts/`) -> the program it starts
const PROGRAMS: [(&str, &str); 15] = [
    ("taskmgr", "kvarts-taskmgr"),
    (TERMINAL, "kvarts-ctl terminal"),
    ("files", "kvarts-ctl files"),
    ("shelf", "kvarts-ctl shelf"),
    ("lock", "loginctl lock-session"),
    ("power_key", "kvarts-ctl power-key"),
    ("shot_region", "kvarts-shot region"),
    ("shot_window", "kvarts-shot window"),
    ("shot_screen", "kvarts-shot screen"),
    ("record", "kvarts-recordd record"),
    ("replay_save", "kvarts-recordd save"),
    ("replay_save_short", "kvarts-recordd save 15"),
    ("replay_toggle", "kvarts-recordd replay"),
    ("record_pause", "kvarts-recordd pause"),
    ("record_mic", "kvarts-recordd mic"),
];

type Commands = Arc<Mutex<HashMap<String, String>>>;

fn strings(v: Option<serde_json::Value>) -> Vec<String> {
    v.and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())).unwrap_or_default()
}

/// the pseudo component of the two drags, which only a mouse button can do (kwin/mouse)
const DRAG: &str = "mouse";

/// one line per mouse or title bar trigger among `keys`
fn mouse_lines(keys: &[String], action: &Action, into: &mut Vec<String>) {
    into.extend(keys.iter().filter(|k| kvarts_keys::mouse(k).is_some() || kvarts_keys::title(k).is_some()).map(|k| format!("{k}\t{}\t{}", action.component, action.name)));
}

fn mouse_dir() -> Result<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| anyhow::anyhow!("no XDG_RUNTIME_DIR"))?).join("kvarts");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn mouse_reload() -> Result<()> {
    std::process::Command::new("busctl")
        .args(["--user", "call", "org.kde.KWin", "/Effects", "org.kde.kwin.Effects", "reconfigureEffect", "s", "kvartsmouse"])
        .stdout(std::process::Stdio::null())
        .status()?;
    Ok(())
}

/// while the flag file is there the effect binds nothing, so that a click with Super reaches the settings window
pub fn mouse_pause(events: tokio::sync::broadcast::Sender<Event>, on: bool) {
    std::thread::spawn(move || {
        let done = mouse_dir().and_then(|dir| {
            let flag = dir.join("recording");
            if on { std::fs::write(flag, "")? } else { let _ = std::fs::remove_file(flag); }
            mouse_reload()
        });
        if let Err(e) = done {
            eprintln!("kvarts-wmd: mouse shortcuts: {e:#}");
        }
        let _ = events.send(Event::MousePaused { on });
    });
}

/// title bar clicks are KWin's own bindings; the rest goes to the KWin effect that binds mouse buttons
fn mouse_apply(lines: &[String]) -> Result<()> {
    if std::env::var_os("KVARTS_NO_APPLY").is_some() {
        return Ok(());
    }
    let (title, buttons): (Vec<&String>, Vec<&String>) = lines.iter().partition(|l| l.starts_with("Title"));
    title_apply(&title)?;
    std::fs::write(mouse_dir()?.join("mousebinds"), buttons.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n"))?;
    mouse_reload()
}

/// a trigger nothing is bound to does nothing; the left button stays KWin's
fn title_apply(lines: &[&String]) -> Result<()> {
    for trigger in kvarts_keys::TITLE {
        let bound = lines.iter().find_map(|l| {
            let mut part = l.split('\t');
            (part.next()? == trigger).then(|| kvarts_keys::title_binding(trigger, part.next()?, part.next()?))?
        });
        let key = match trigger {
            "TitleMMB" => "CommandActiveTitlebar2",
            "TitleRMB" => "CommandActiveTitlebar3",
            _ => "CommandTitlebarWheel",
        };
        std::process::Command::new("kwriteconfig6")
            .args(["--file", "kwinrc", "--group", "MouseBindings", "--key", key, bound.map_or("Nothing", |b| b.1)])
            .status()?;
    }
    std::process::Command::new("busctl")
        .args(["--user", "call", "org.kde.KWin", "/KWin", "org.kde.KWin", "reconfigure"])
        .stdout(std::process::Stdio::null())
        .status()?;
    Ok(())
}

/// what the settings ask for, the command behind each `runN` action, the mouse shortcuts, and the actions whose keys
/// are only a default
fn wanted(reg: &Registry, themes: &kvarts_config::Themes, store: &Store) -> (Vec<Wanted>, HashMap<String, String>, Vec<String>, BTreeSet<Action>) {
    let mut out = vec![];
    let mut mouse = vec![];
    let mut by_default = BTreeSet::new();
    let mut commands = HashMap::new();
    let get = |k: &str| store.effective(reg, themes, k);
    // the fields of sections that are not shown (a package that is not in use) ask for nothing: their
    // actions are not in the list, and `apply` unregisters what is not in it
    let fields = reg.pages.iter().flat_map(|p| p.sections.iter()).filter(|s| s.shown(&get)).flat_map(|s| s.field.iter());
    for f in fields {
        match f.kind {
            Kind::Shortcut => {
                let Some(action) = f.shortcut.as_deref().and_then(Action::from_id) else { continue };
                let chosen = store.get(&f.key);
                let default = chosen.is_none();
                let mut keys = strings(Some(chosen.unwrap_or_else(|| Registry::default_of(f))));
                mouse_lines(&keys, &action, &mut mouse);
                if action.component == DRAG {
                    continue;
                }
                if default {
                    // an empty list would clear the keys KWin or another program gave its action
                    if action.component != OWN {
                        keys.retain(|k| kvarts_keys::parse(k).is_some());
                        if keys.is_empty() {
                            continue;
                        }
                    }
                    by_default.insert(action.clone());
                }
                // a few shortcuts start a program of the session instead of asking the shell
                if action.component == OWN && let Some(program) = PROGRAMS.iter().find(|(n, _)| *n == action.name).map(|p| p.1) {
                    commands.insert(action.name.clone(), program.to_string());
                }
                out.push(Wanted { action, title: f.title.get("en"), keys });
            }
            Kind::Commands => {
                for (n, line) in strings(store.get(&f.key)).iter().enumerate() {
                    let Some((keys, command)) = line.split_once('\t') else { continue };
                    let name = format!("run{n}");
                    let action = Action::new(OWN, &name);
                    mouse_lines(&[keys.to_string()], &action, &mut mouse);
                    out.push(Wanted { action, title: command.to_string(), keys: vec![keys.to_string()] });
                    commands.insert(name, command.to_string());
                }
            }
            _ => {}
        }
    }
    // a key the user chose replaces KWin's own, or Meta+D would still hide the taskbar
    if store.get(SHOW_DESKTOP_KEY).is_some() && out.iter().any(|w| w.action == Action::new(OWN, SHOW_DESKTOP)) {
        let native = Action::new("kwin", "Show Desktop");
        out.push(Wanted { title: native.name.clone(), action: native, keys: vec![] });
    }
    system_wanted(store.get(kvarts_keys::SYSTEM), &mut out, &mut mouse);
    (out, commands, mouse, by_default)
}

/// A default is only a default: a key the user chose for something else stays there, and it is not taken from another
/// program for an action of KWin or for the terminal. KWin's actions, ours and those of Plasma's shell (which does not
/// run in this session) give way.
fn defaults_give_way(list: &mut Vec<Wanted>, by_default: &BTreeSet<Action>, holders: impl Fn(i32) -> Vec<Action>) {
    let chosen: BTreeSet<i32> = list.iter().filter(|w| !by_default.contains(&w.action))
        .flat_map(|w| w.keys.iter().filter_map(|k| kvarts_keys::parse(k))).collect();
    let taken = |code| holders(code).iter().any(|h| ![OWN, "kwin", "plasmashell"].contains(&h.component.as_str()));
    for w in list.iter_mut().filter(|w| by_default.contains(&w.action)) {
        let guarded = w.action.component != OWN || w.action.name == TERMINAL;
        w.keys.retain(|k| kvarts_keys::parse(k).is_none_or(|c| !chosen.contains(&c) && !(guarded && taken(c))));
    }
    // a borrowed action left with no key would have its own ones cleared
    list.retain(|w| w.action.component == OWN || !by_default.contains(&w.action) || !w.keys.is_empty());
}

/// The default key is taken only from KWin's own "Show Desktop": someone who gave it to another action keeps it there
fn spare_default(list: &mut [Wanted], holders: impl Fn(i32) -> Vec<Action>) {
    let (own, native) = (Action::new(OWN, SHOW_DESKTOP), Action::new("kwin", "Show Desktop"));
    for w in list.iter_mut().filter(|w| w.action == own) {
        w.keys.retain(|k| kvarts_keys::parse(k).is_none_or(|c| holders(c).iter().all(|h| *h == own || *h == native)));
    }
}

/// the actions no manifest lists, which the settings page builds from KGlobalAccel: only what the user chose
fn system_wanted(table: Option<serde_json::Value>, out: &mut Vec<Wanted>, mouse: &mut Vec<String>) {
    let Some(serde_json::Value::Object(components)) = table else { return };
    for (component, actions) in components {
        let Some(actions) = actions.as_object() else { continue };
        for (name, keys) in actions {
            let action = Action::new(&kvarts_keys::system_name(&component), &kvarts_keys::system_name(name));
            // our own actions and the listed ones are the manifests' business
            if action.component == OWN || out.iter().any(|w| w.action == action) {
                continue;
            }
            let keys = strings(Some(keys.clone()));
            mouse_lines(&keys, &action, mouse);
            out.push(Wanted { title: action.name.clone(), action, keys });
        }
    }
}

/// Super + key acts on the window under the pointer, as Super + button does: KWin's window actions only know the
/// active one, so those keys go to the effect's twin of the action (kwin/mouse). Without the effect, or with an older
/// one still loaded that has no twin, they stay where they are.
fn under_pointer(bus: &Accel, list: Vec<Wanted>) -> Vec<Wanted> {
    let loaded = std::process::Command::new("busctl")
        .args(["--user", "call", "org.kde.KWin", "/Effects", "org.kde.kwin.Effects", "isEffectLoaded", "s", "kvartsmouse"])
        .output()
        .is_ok_and(|o| o.stdout.starts_with(b"b true"));
    if loaded { split_pointer(list, |twin| bus.exists(twin)) } else { list }
}

fn split_pointer(list: Vec<Wanted>, exists: impl Fn(&Action) -> bool) -> Vec<Wanted> {
    let mut out = vec![];
    for mut w in list {
        let a = &w.action;
        let on_window = a.component == "kwin"
            && (a.name.starts_with("Window ") || a.name.ends_with("Opacity") || a.name == "Toggle Window Raise/Lower");
        let twin = Action::new("kwin", &format!("Pointer {}", w.action.name));
        if on_window && exists(&twin) {
            let (meta, rest) = std::mem::take(&mut w.keys).into_iter().partition(|k| k.split('+').any(|p| p == "Meta"));
            w.keys = rest;
            out.push(Wanted { action: twin, title: w.title.clone(), keys: meta });
        }
        out.push(w);
    }
    out
}

/// Answers `Command::Shortcuts`. Nothing is kept: it is asked for when a person opens the list, and has to be true then.
pub fn send_list(events: tokio::sync::broadcast::Sender<Event>) {
    std::thread::spawn(move || {
        // the settings alone would name keys that another program holds: what KGlobalAccel says is what works
        let all = Accel::new().and_then(|bus| bus.all()).unwrap_or_else(|e| {
            eprintln!("kvarts-wmd: list of shortcuts: {e:#}");
            vec![]
        });
        let (reg, themes, store) = (Registry::load(), kvarts_config::Themes::load(), Store::load());
        let lang = kvarts_config::i18n::ui_lang(store.get("locale.lang").as_ref().and_then(|v| v.as_str()));
        let groups = list(&reg, &|k| store.effective(&reg, &themes, k), &|k| store.get(k), all, &lang);
        let _ = events.send(Event::Shortcuts { groups });
    });
}

type Get<'a> = &'a dyn Fn(&str) -> Option<serde_json::Value>;

/// The actions that have keys, in the sections of the settings, then those of other programs under the program's name.
/// `get` is a value with every layer applied, `own` only what the user set; `all` is what KGlobalAccel has bound.
fn list(reg: &Registry, get: Get, own: Get, all: Vec<Listed>, lang: &str) -> Vec<ShortcutGroup> {
    let tr = |s: &str| kvarts_config::i18n::catalog(lang).tr(s);
    let is_mouse = |k: &String| kvarts_keys::mouse(k).is_some() || kvarts_keys::title(k).is_some();
    let bound = |a: &Action| -> Vec<String> {
        // the Super keys of a window action are held by its twin (`split_pointer`)
        let twin = Action::new("kwin", &format!("Pointer {}", a.name));
        let mine = |l: &&Listed| l.action == *a || a.component == "kwin" && l.action == twin;
        let mut keys: Vec<String> = vec![];
        for k in all.iter().filter(mine).flat_map(|l| l.keys.iter().map(|&k| kvarts_keys::format(k))) {
            if !keys.contains(&k) { keys.push(k) }
        }
        keys
    };
    let mut groups: Vec<ShortcutGroup> = vec![];
    let mut listed: Vec<Action> = vec![];
    for (section, shown) in reg.pages.iter().flat_map(|p| p.sections.iter()).map(|s| (s, s.shown(get))) {
        let mut items = vec![];
        for f in &section.field {
            match f.kind {
                Kind::Shortcut => {
                    let Some(action) = f.shortcut.as_deref().and_then(Action::from_id) else { continue };
                    if shown {
                        let set = own(&f.key).unwrap_or_else(|| Registry::default_of(f));
                        let mut keys = bound(&action);
                        keys.extend(strings(Some(set)).into_iter().filter(is_mouse));
                        items.push(ShortcutItem { title: f.title.get(lang), keys });
                    }
                    listed.push(action);
                }
                Kind::Commands if shown => {
                    for (n, line) in strings(own(&f.key)).iter().enumerate() {
                        let Some((key, command)) = line.split_once('\t') else { continue };
                        let mut keys = bound(&Action::new(OWN, &format!("run{n}")));
                        keys.extend(Some(key.to_string()).filter(is_mouse));
                        items.push(ShortcutItem { title: command.to_string(), keys });
                    }
                }
                _ => {}
            }
        }
        items.retain(|i| !i.keys.is_empty());
        if !items.is_empty() {
            groups.push(ShortcutGroup { title: section.title.get(lang), items });
        }
    }
    let mut rest: Vec<&Listed> = all.iter().filter(|l| {
        let a = &l.action;
        a.component != OWN && !listed.contains(a) && !(a.component == "kwin" && a.name.starts_with("Pointer "))
    }).collect();
    rest.sort_by_cached_key(|l| (l.action.component != "kwin", l.component_title.to_lowercase(), l.action.component.clone(), l.title.to_lowercase()));
    for program in rest.chunk_by(|a, b| a.action.component == b.action.component) {
        let items: Vec<ShortcutItem> = program.iter().map(|l| {
            let key = kvarts_keys::system_key(&l.action);
            let mut keys = bound(&l.action);
            keys.extend(strings(own(&key)).into_iter().filter(is_mouse));
            ShortcutItem { title: l.title.clone(), keys }
        }).filter(|i| !i.keys.is_empty()).collect();
        if !items.is_empty() {
            // KWin is a name few know; what it does is what is looked for
            let title = if program[0].action.component == "kwin" { tr("Windows and desktops") } else { program[0].component_title.clone() };
            groups.push(ShortcutGroup { title, items });
        }
    }
    groups
}

/// in a service of its own: it must not die with a restart of kvarts-wmd
fn spawn(command: &str) {
    if command.trim().is_empty() {
        return;
    }
    if std::env::var_os("KVARTS_NO_APPLY").is_some() {
        eprintln!("kvarts-wmd: would run: {command}");
        return;
    }
    let run = std::process::Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", "--slice=app.slice", "--expand-environment=no", "--", "sh", "-c", command])
        .status();
    if !run.is_ok_and(|s| s.success()) {
        eprintln!("kvarts-wmd: could not run: {command}");
    }
}

fn listen(sh: Arc<Shared>, commands: Commands) -> Result<()> {
    let bus = Accel::new()?;
    let mut last: HashMap<String, std::time::Instant> = HashMap::new();
    for name in bus.presses()? {
        // key repeat or a stuck key must not start a process per press
        if last.get(&name).is_some_and(|t| t.elapsed() < Duration::from_millis(150)) { continue }
        last.insert(name.clone(), std::time::Instant::now());
        if name == SHOW_DESKTOP {
            if sh.cmd_tx.try_send(r#"{"cmd":"show_desktop"}"#.to_string().into()).is_err() {
                eprintln!("kvarts-wmd: the KWin script takes no commands, the desktop is not shown");
            }
            continue;
        }
        if let Some(command) = commands.lock().unwrap().get(&name).cloned() {
            if RUNNING.fetch_add(1, Ordering::SeqCst) >= 8 {
                RUNNING.fetch_sub(1, Ordering::SeqCst);
                eprintln!("kvarts-wmd: too many shortcut commands starting, skipped: {command}");
                continue;
            }
            std::thread::spawn(move || { spawn(&command); RUNNING.fetch_sub(1, Ordering::SeqCst); });
        } else {
            let output = sh.state.lock().unwrap().pointer.clone();
            let _ = sh.events.send(Event::Shortcut { name, output });
        }
    }
    Ok(())
}

/// A cheap fingerprint of the user's settings (names, sizes and times of the files under the config
/// folder, three levels down; looked at every 5 s): parsing them every second only to find nothing changed was the idle cost.
fn stamp(dir: &std::path::Path, depth: u8, into: &mut u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
        *into = into.rotate_left(5) ^ t ^ m.len() ^ e.file_name().len() as u64;
        if m.is_dir() && depth > 0 {
            stamp(&e.path(), depth - 1, into);
        }
    }
}

pub fn start(sh: Arc<Shared>) {
    std::thread::spawn(move || {
        let bus = match Accel::new() {
            Ok(b) => b,
            Err(e) => return eprintln!("kvarts-wmd: no shortcuts: {e:#}"),
        };
        let commands: Commands = Default::default();
        let mut done: Option<(String, Vec<Wanted>, Vec<String>)> = None;
        let mut listening = false;
        let (mut seen, mut beat) = (None::<u64>, 0u32);
        let mut first = true;
        loop {
            if !std::mem::take(&mut first) {
                std::thread::sleep(Duration::from_secs(5));
            }
            let Some(owner) = bus.owner() else { continue };
            // settings are read again only when a file under the config folder changed (and once a minute
            // regardless, for what lies outside it: an installed package's defaults)
            let mut now = 0u64;
            stamp(&kvarts_config::store::config_dir(), 3, &mut now);
            beat += 1;
            let owner_same = done.as_ref().is_some_and(|(o, ..)| *o == owner);
            if owner_same && seen == Some(now) && beat < 12 {
                continue;
            }
            beat = 0;
            seen = Some(now);
            // packages come and go: read the manifests again whenever the settings are
            let reg = Registry::load();
            let themes = kvarts_config::Themes::load();
            let store = Store::load();
            let (mut list, run, mouse, by_default) = wanted(&reg, &themes, &store);
            defaults_give_way(&mut list, &by_default, |code| bus.holders(code).unwrap_or_default());
            if store.get(SHOW_DESKTOP_KEY).is_none() {
                spare_default(&mut list, |code| bus.holders(code).unwrap_or_default());
            }
            *commands.lock().unwrap() = run;
            let mut list = under_pointer(&bus, list);
            // a program that was removed, or has not started yet (the next round finds it)
            list.retain(|w| w.action.component == OWN || bus.exists(&w.action));
            if done.as_ref().is_some_and(|(o, l, m)| *o == owner && *l == list && *m == mouse) {
                continue;
            }
            for name in OLD.iter().map(|s| s.to_string()).chain((1..=9).map(|i| format!("Kvarts: Task {i}"))) {
                let old = Action::new("kwin", &name);
                if bus.exists(&old) {
                    let _ = bus.unregister(&old);
                }
            }
            match kvarts_keys::apply(&bus, &list) {
                Ok(()) => {
                    // after the actions exist: the effect only names them
                    if let Err(e) = mouse_apply(&mouse) {
                        eprintln!("kvarts-wmd: mouse shortcuts: {e:#}");
                    }
                    done = Some((owner, list, mouse));
                }
                Err(e) => {
                    eprintln!("kvarts-wmd: shortcuts: {e:#}");
                    continue;
                }
            }
            if !listening {
                listening = true;
                let (sh, commands) = (sh.clone(), commands.clone());
                std::thread::spawn(move || {
                    if let Err(e) = listen(sh, commands) {
                        eprintln!("kvarts-wmd: shortcut presses: {e:#}");
                    }
                });
            }
        }
    });
}

pub fn restore() -> Result<()> {
    if Accel::new().is_ok_and(|b| b.running()) {
        return Ok(()); // KWin would write its own state over the file
    }
    kvarts_keys::restore_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_keys_of_unlisted_actions_are_wanted() {
        let key = kvarts_keys::system_key(&Action::new("a.desktop", "_launch"));
        assert_eq!(key, "keys.sys.a%2Edesktop._launch");
        let table = serde_json::json!({"a%2Edesktop": {"_launch": ["Ctrl+Alt+T", "Meta+Mouse4"]}, "kwin": {"Window Close": []}});
        let listed = Wanted { action: Action::new("kwin", "Window Close"), title: "c".into(), keys: vec!["Alt+F4".into()] };
        let (mut out, mut mouse) = (vec![listed.clone()], vec![]);
        system_wanted(Some(table), &mut out, &mut mouse);
        assert_eq!(out.len(), 2);
        assert_eq!((&out[0], out[1].action.component.as_str()), (&listed, "a.desktop"));
        assert_eq!(mouse, ["Meta+Mouse4\ta.desktop\t_launch"]);
    }

    #[test]
    fn the_list_says_what_the_keys_do_now() {
        let section = r#"
            id = "w"
            title = "Windows"
            [[field]]
            key = "keys.close"
            kind = "shortcut"
            shortcut = "kwin/Window Close"
            default = ["TitleMMB"]
            title = "Close"
            [[field]]
            key = "keys.none"
            kind = "shortcut"
            shortcut = "kvarts/none"
            default = ["Meta+N"]
            title = "Taken by another program"
            [[field]]
            key = "keys.run"
            kind = "commands"
            title = "Commands"
        "#;
        let page = kvarts_config::PageDef { page: toml::from_str("id = \"shortcuts\"\ngroup = \"desktop\"\ntitle = \"Shortcuts\"").unwrap(), sections: vec![toml::from_str(section).unwrap()] };
        let reg = Registry { pages: vec![page], ..Default::default() };
        let on = |component: &str, name: &str, keys: &[&str]| Listed {
            action: Action::new(component, name), component_title: component.to_uppercase(), title: name.into(),
            keys: keys.iter().map(|k| kvarts_keys::parse(k).unwrap()).collect(),
        };
        let all = vec![
            on("kwin", "Window Close", &["Alt+F4"]), on("kwin", "Pointer Window Close", &["Meta+Q"]), on("kwin", "Edge", &[]),
            on("kvarts", "none", &[]), on("kvarts", "run0", &["Meta+T"]), on("player", "Next", &["Media Next"]),
        ];
        let own = |k: &str| (k == "keys.run").then(|| serde_json::json!(["Meta+T\tghostty"]));
        let got: Vec<(String, Vec<(String, String)>)> = list(&reg, &|_| None, &own, all, "en").into_iter()
            .map(|g| (g.title, g.items.into_iter().map(|i| (i.title, i.keys.join(" "))).collect())).collect();
        let row = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(got, [
            ("Windows".to_string(), vec![row("Close", "Alt+F4 Meta+Q TitleMMB"), row("ghostty", "Meta+T")]),
            ("PLAYER".to_string(), vec![row("Next", "Media Next")]),
        ]);
    }

    #[test]
    fn default_show_desktop_key_leaves_another_holder_alone() {
        let (own, native) = (Action::new(OWN, SHOW_DESKTOP), Action::new("kwin", "Show Desktop"));
        let claimed = |held: Vec<Action>| {
            let mut list = [Wanted { action: own.clone(), title: "d".into(), keys: vec!["Meta+D".into()] }];
            spare_default(&mut list, |_| held.clone());
            list[0].keys.len()
        };
        assert_eq!(claimed(vec![]), 1);
        assert_eq!(claimed(vec![native.clone()]), 1);
        assert_eq!(claimed(vec![own.clone()]), 1);
        assert_eq!(claimed(vec![Action::new("kwin", "ShowDesktopScreen")]), 0);
    }

    #[test]
    fn a_default_key_gives_way() {
        let wanted = |component: &str, name: &str, keys: &[&str]| Wanted {
            action: Action::new(component, name), title: name.into(), keys: keys.iter().map(|k| k.to_string()).collect(),
        };
        let mut list = vec![
            wanted("kwin", "Window Minimize", &["Meta+Z"]),
            wanted("kwin", "Window Close", &["Alt+F4", "Meta+X"]),
            wanted("kwin", "Overview", &["Meta+Tab"]),
            wanted(OWN, TERMINAL, &["Meta+Return"]),
            wanted(OWN, "looks", &["Meta+Q"]),
            wanted("a.desktop", "_launch", &["Meta+X"]),
        ];
        let by_default = list[..5].iter().map(|w| w.action.clone()).collect();
        let (minimize, tab, enter) = (kvarts_keys::parse("Meta+Z").unwrap(), kvarts_keys::parse("Meta+Tab").unwrap(), kvarts_keys::parse("Meta+Return").unwrap());
        defaults_give_way(&mut list, &by_default, |code| match code {
            c if c == minimize || c == enter => vec![Action::new("b.desktop", "_launch")],
            c if c == tab => vec![Action::new("kwin", "Walk Through Windows")],
            _ => vec![],
        });
        let got: Vec<(&str, usize)> = list.iter().map(|w| (w.action.name.as_str(), w.keys.len())).collect();
        // Minimize is gone, so KWin keeps its own key; the chosen Meta+X is not given to Close
        assert_eq!(got, [("Window Close", 1), ("Overview", 1), (TERMINAL, 0), ("looks", 1), ("_launch", 1)]);
    }

    #[test]
    fn every_default_shortcut_is_a_trigger() {
        let text = include_str!("../../../settings/75-shortcuts.toml");
        let keys = text.lines().filter_map(|l| l.trim().strip_prefix("default = [")).flat_map(|l| l.split('"').skip(1).step_by(2));
        for k in keys {
            assert!(kvarts_keys::parse(k).is_some() || kvarts_keys::mouse(k).is_some() || kvarts_keys::title(k).is_some(), "{k}");
        }
    }

    #[test]
    fn super_keys_of_window_actions_go_to_the_pointer_twin() {
        let keys = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        let close = Wanted { action: Action::new("kwin", "Window Close"), title: "c".into(), keys: keys(&["Alt+F4", "Meta+X"]) };
        let desktop = Wanted { action: Action::new("kwin", "Show Desktop"), title: "d".into(), keys: keys(&["Meta+D"]) };
        assert_eq!(split_pointer(vec![close.clone()], |_| false), std::slice::from_ref(&close));
        let out = split_pointer(vec![close, desktop.clone()], |_| true);
        assert_eq!((out[0].action.name.as_str(), &out[0].keys), ("Pointer Window Close", &keys(&["Meta+X"])));
        assert_eq!((out[1].action.name.as_str(), &out[1].keys), ("Window Close", &keys(&["Alt+F4"])));
        assert_eq!(out[2], desktop);
    }
}
