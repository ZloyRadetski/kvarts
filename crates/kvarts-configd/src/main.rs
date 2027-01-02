//! kvarts-configd — one place that knows the effective configuration.
//! Watches the active profile (the Settings app and users edit it) and the connected monitors,
//! serves `config.sock` (JSON lines: snapshot on connect + after every change; `set` / `reset`,
//! optionally for one screen, and `profile` commands). `preview` shows values that are still being edited:
//! sent on to the clients, never written, gone when its sender disconnects.
use anyhow::Result;
use kvarts_config::{monitors::Monitor, Registry, Store, Themes};
use kvarts_proto::{ConfigCommand, ConfigEvent, ConfigPreview};
use std::{
    sync::{Arc, Mutex, RwLock},
    time::{Duration, SystemTime},
};
use tokio::sync::broadcast;

mod portal;

/// what is installed: the descriptions of the settings, the themes and the rices
struct Installed {
    reg: Registry,
    themes: Themes,
}

impl Installed {
    fn load() -> Installed {
        let mut themes = Themes::load();
        themes.pictures = Some(kvarts_ipc::runtime_dir().join("parts"));
        Installed { reg: Registry::load(), themes }
    }
}

struct Core {
    /// read again when something is installed, removed or edited
    installed: RwLock<Arc<Installed>>,
    store: Mutex<Store>,
    monitors: Mutex<Vec<Monitor>>,
    events: broadcast::Sender<ConfigEvent>,
    /// lock order: this one before `store`. Held while an event is built and sent, so their order is kept
    preview: Mutex<Previewing>,
    /// the time of the stored files that `store` holds: as last read, or as written by ourselves
    loaded: Mutex<Option<SystemTime>>,
    /// cached effective_json from the latest publish/load so new client connects do not rescan packages/slots/profiles
    cached_values: Mutex<Option<serde_json::Value>>,
}

#[derive(Default)]
struct Previewing {
    /// as the client sent it, without what may not be previewed
    edits: ConfigPreview,
    /// the connection it came from
    owner: u64,
    /// drop it with the next reload: the client saved, and the old values must not show in between
    drop_on_reload: bool,
}

impl Core {
    fn installed(&self) -> Arc<Installed> {
        self.installed.read().unwrap().clone()
    }
    fn snapshot_with(&self, p: &Previewing, fresh: bool) -> ConfigEvent {
        let i = self.installed();
        let mons = self.monitors.lock().unwrap().clone();
        let st = self.store.lock().unwrap();
        let values = if !fresh {
            if let Some(v) = self.cached_values.lock().unwrap().as_ref() {
                v.clone()
            } else {
                let v = st.effective_json(&i.reg, &i.themes, &mons);
                *self.cached_values.lock().unwrap() = Some(v.clone());
                v
            }
        } else {
            let v = st.effective_json(&i.reg, &i.themes, &mons);
            *self.cached_values.lock().unwrap() = Some(v.clone());
            v
        };
        ConfigEvent::Snapshot { values, preview: shown(&st, &i.themes, &p.edits) }
    }
    fn snapshot(&self) -> ConfigEvent {
        if kvarts_ipc::alive::probing() {
            // verify every lock is healthy without rebuilding the full effective_json tree every 15 s
            let _i = self.installed();
            let _m = self.monitors.lock().unwrap();
            let _s = self.store.lock().unwrap();
            let _p = self.preview.lock().unwrap();
            return ConfigEvent::Snapshot { values: serde_json::Value::Null, preview: ConfigPreview::default() };
        }
        self.snapshot_with(&self.preview.lock().unwrap(), false)
    }
    fn send_preview(&self, p: &Previewing) {
        let shown = shown(&self.store.lock().unwrap(), &self.installed().themes, &p.edits);
        let _ = self.events.send(ConfigEvent::Preview(shown));
    }
    /// `owner`'s preview is now `edits`; true = it is dropped only after the store is read again
    fn set_preview(&self, owner: u64, mut edits: ConfigPreview) -> bool {
        let i = self.installed();
        edits.values.retain(|k, _| kvarts_config::preview::allowed(&i.reg, k));
        for m in edits.monitors.values_mut() {
            m.retain(|k, _| kvarts_config::preview::allowed(&i.reg, k) && i.reg.field(k).is_some_and(|f| f.per_monitor()));
        }
        edits.monitors.retain(|_, m| !m.is_empty());
        let mut p = self.preview.lock().unwrap();
        if edits.is_empty() {
            if p.owner != owner || p.edits.is_empty() {
                return false;
            }
            if self.store.lock().unwrap().mtime() != *self.loaded.lock().unwrap() {
                p.drop_on_reload = true;
                return true;
            }
        } else if p.edits == edits && p.owner == owner {
            return false;
        }
        *p = Previewing { edits, owner, drop_on_reload: false };
        self.send_preview(&p);
        false
    }
    /// run every `apply` command whose rendered text changed (its own value, another setting it names,
    /// or a theme colour `{palette.x}`); identical commands of several fields run once
    fn apply_changes(&self, old: &Store) {
        self.apply_changes_from(old, &self.installed().themes);
    }
    /// `themes`: those `old` was shown with
    fn apply_changes_from(&self, old: &Store, themes: &Themes) {
        let (now, new) = (self.installed(), self.store.lock().unwrap());
        for (key, cmd) in changes((old, themes), (&new, &now.themes), &now.reg) {
            kvarts_config::apply::run_cmd(&cmd);
            eprintln!("kvarts-configd: apply {key}: {cmd}");
        }
    }
    /// the interface language follows `locale.lang`; on a change (or an edited catalog) the shell's
    /// copy of the translations is rewritten
    fn sync_i18n(&self, check_files: bool) {
        let lang = kvarts_config::i18n::ui_lang(self.store.lock().unwrap().get("locale.lang").as_ref().and_then(|v| v.as_str()));
        let changed = if kvarts_config::i18n::current().lang != lang {
            kvarts_config::i18n::set_lang(&lang);
            true
        } else {
            check_files && kvarts_config::i18n::refresh()
        };
        if changed || !i18n_file().exists() {
            let c = kvarts_config::i18n::current();
            eprintln!("kvarts-configd: language {} ({} translations)", c.lang, c.len());
            if let Err(e) = kvarts_config::i18n::write_json(&i18n_file()) {
                eprintln!("kvarts-configd: cannot write {}: {e}", i18n_file().display());
            }
        }
    }
    /// Write what a command made of `old`; false = it changed nothing, so there is nothing to tell either.
    /// Our own write is not news for the watcher, unless somebody else's is waiting there too.
    fn save(&self, st: &Store, old: &Store) -> anyhow::Result<bool> {
        let mut loaded = self.loaded.lock().unwrap();
        let current = st.mtime() == *loaded;
        if current && st.same_values(old) {
            return Ok(false);
        }
        st.save()?;
        if current {
            *loaded = st.mtime();
        }
        Ok(true)
    }
    /// Somebody else (Settings, an editor, a profile switch) wrote the files and the watcher has not come to it
    /// yet: read them first, or the next save would put our older values over theirs. True = it was so.
    fn catch_up(&self, st: &mut Store) -> bool {
        let mut loaded = self.loaded.lock().unwrap();
        if st.mtime() == *loaded {
            return false;
        }
        *st = st.reload();
        *loaded = st.mtime();
        true
    }
    /// `reread`: the store was just loaded from files of this time
    fn publish(&self, reread: Option<Option<SystemTime>>) {
        let mut p = self.preview.lock().unwrap();
        if let Some(stamp) = reread {
            *self.loaded.lock().unwrap() = stamp;
            // the saved values go out in the same event that ends the preview
            if p.drop_on_reload {
                *p = Previewing::default();
            }
        }
        let snapshot = self.snapshot_with(&p, true);
        // before the event: a slot restarted for another package must find its grants.
        // Not under test: those tests must not write into the running session (or into each other).
        if !cfg!(test) {
            write_grants(&snapshot);
            write_lockscreen_state(&snapshot);
            write_kwin_look(&snapshot);
            write_glass(&snapshot);
        }
        let _ = self.events.send(snapshot);
    }
}

/// the preview as the clients get it: theme edits go out resolved, so that "" (back to the theme's own) is its colour
fn shown(st: &Store, themes: &Themes, edits: &ConfigPreview) -> ConfigPreview {
    let mut out = edits.clone();
    let edited = |k: &str| edits.values.get(k).cloned().or_else(|| st.look(k));
    // the colours of the parts are those of the theme, so they change with it
    if out.values.keys().any(|k| k.starts_with("theme.") || k.starts_with("style.") || k == kvarts_config::style::LESS_TRANSPARENCY) {
        out.values.retain(|k, _| !k.starts_with("style."));
        out.values.insert("style".into(), themes.style_for_shell(&edited, &themes.resolve_with(&edited)).to_json());
    }
    let mut themed: Vec<String> = out.values.keys().filter(|k| kvarts_config::preview::theme_override(k)).cloned().collect();
    // the colours of the wallpaper change all the others
    let repaint = out.values.keys().any(|k| k.starts_with("theme.wallpaper"));
    if themed.is_empty() && !repaint {
        return out;
    }
    let resolved = themes.resolve_with(&edited);
    if repaint {
        themed.extend(resolved.colors.keys().map(|c| format!("theme.colors.{c}")));
    }
    let resolved = resolved.to_json();
    for key in themed {
        // `theme.colors.accent` → /colors/accent of the resolved theme
        let path = key["theme".len()..].replace('.', "/");
        match resolved.pointer(&path) {
            Some(v) => out.values.insert(key, v.clone()),
            None => out.values.remove(&key),
        };
    }
    out
}

/// what is wrong in the rice in use, for the journal: its author edits it while it is on the screen
fn report_rice(i: &Installed, store: &Store) {
    if let Some(r) = i.themes.rices.chosen(&|k| store.look(k)).filter(|r| !r.builtin) {
        for said in kvarts_config::check::rice_said(&r.dir, &i.reg) {
            eprintln!("kvarts-configd: rice {}: {said}", r.id);
        }
    }
}

/// KWin rewrites this file on every change of the screen setup (rotation included)
fn screens_stamp() -> Option<std::time::SystemTime> {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    std::fs::metadata(cfg.join("kwinoutputconfig.json")).and_then(|m| m.modified()).ok()
}

fn screens_dir() -> Option<std::path::PathBuf> {
    Some(std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")))
}

/// a thread that waits on an inotify instance for the watched folders and wakes `wake` on any change
/// (create / write finished / rename / delete); wakes itself every 2 s to pick up a changed folder list
fn spawn_inotify(watched: Arc<Mutex<Vec<std::path::PathBuf>>>, wake: Arc<tokio::sync::Notify>) {
    use std::os::unix::ffi::OsStrExt;
    std::thread::spawn(move || {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            eprintln!("kvarts-configd: inotify unavailable, polling only");
            return;
        }
        let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB;
        let mut buf = [0u8; 4096];
        loop {
            let dirs = watched.lock().unwrap().clone();
            for d in dirs {
                if let Ok(c) = std::ffi::CString::new(d.as_os_str().as_bytes()) {
                    // idempotent: re-adding a watched folder only refreshes the mask
                    unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask) };
                }
            }
            let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut p, 1, 15000) } > 0 {
                // drain everything queued: one wake for the burst
                while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
                wake.notify_one();
            }
        }
    });
}

/// absolute pointers (a VM's mouse) follow the screen's rotation — see kvarts_config::input
fn map_pointers() {
    std::thread::spawn(|| {
        let n = kvarts_config::input::map_absolute_pointers();
        if n > 0 {
            eprintln!("kvarts-configd: {n} absolute pointer(s) turned with the screen");
        }
    });
}

/// What KWin keeps itself takes our default only while nobody has chosen, here or in another desktop: the keyboard
/// layouts (`layouts` is the command that sets ours) and tapping on a touchpad.
fn first_choices(layouts: Option<String>) {
    let chosen = |file: &str, entry: &str| {
        std::fs::read_to_string(kvarts_config::desktop::config_home().join(file)).is_ok_and(|t| has_entry(&t, entry))
    };
    if let Some(cmd) = layouts.filter(|_| !chosen("kxkbrc", "LayoutList")) {
        kvarts_config::apply::run_cmd(&cmd);
    }
    if !chosen("kcminputrc", "TapToClick") {
        std::thread::spawn(|| {
            for mut m in kvarts_config::mice::list() {
                m.set("tapToClick", &serde_json::Value::Bool(false));
            }
        });
    }
}

fn has_entry(text: &str, entry: &str) -> bool {
    text.lines().any(|l| l.trim_start().strip_prefix(entry).is_some_and(|rest| rest.trim_start().starts_with('=')))
}

fn write_grants(e: &ConfigEvent) {
    let ConfigEvent::Snapshot { values, .. } = e else { return };
    let text = serde_json::to_string(&kvarts_config::grants::of(values)).unwrap_or_default();
    let path = kvarts_ipc::grants::file();
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    let tmp = path.with_extension("json.part");
    let dir = path.parent().map(std::fs::create_dir_all);
    if let Err(e) = dir.transpose().and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, &path)) {
        eprintln!("kvarts-configd: cannot write {}: {e}", path.display());
    }
}

fn lockscreen_state_file() -> std::path::PathBuf {
    kvarts_config::packages::data_home().join("plasma/shells/org.kvarts.lockscreen/contents/lockscreen/state.js")
}

/// The style for the lock screen, which draws every part itself: whatever a rice says, no code of its own goes there.
fn parts_of_lockscreen(style: Option<&serde_json::Value>) -> serde_json::Value {
    fn drop_code(v: &mut serde_json::Value) {
        if let Some(o) = v.as_object_mut() {
            o.remove("code");
            o.values_mut().for_each(drop_code);
        }
    }
    let mut style = style.cloned().unwrap_or_else(|| serde_json::json!({}));
    drop_code(&mut style);
    style
}

/// Public-only JS state for the pure-QtQuick lockscreen host (`org.kvarts.lockscreen`).
/// Never writes proxy/Wi-Fi secrets or unrelated settings.
fn lockscreen_state_js(values: &serde_json::Value, fallback_url: &str, i18n_messages: &serde_json::Value) -> String {
    let package_url = values.pointer("/slots/lockscreen/file").and_then(|v| v.as_str()).unwrap_or("");
    let layout_file = std::env::var_os("XDG_RUNTIME_DIR")
        .map(|d| format!("file://{}/kvarts/layout", std::path::PathBuf::from(d).display()))
        .unwrap_or_default();
    let state = serde_json::json!({
        "packageUrl": package_url,
        "fallbackUrl": fallback_url,
        "layoutFile": layout_file,
        "theme": values.get("theme").cloned().unwrap_or_else(|| serde_json::json!({})),
        "style": parts_of_lockscreen(values.get("style")),
        "lockscreen": values.get("lockscreen").cloned().unwrap_or_else(|| serde_json::json!({})),
        "greeter": values.get("greeter").cloned().unwrap_or_else(|| serde_json::json!({})),
        "anim": { "enabled": values.pointer("/anim/enabled"), "scale": values.pointer("/anim/scale") },
        "i18n": i18n_messages,
    });
    let json = serde_json::to_string(&state).unwrap_or_else(|_| "{}".into());
    format!(".pragma library\nvar data = {json};\n")
}

fn write_lockscreen_state(e: &ConfigEvent) {
    let ConfigEvent::Snapshot { values, .. } = e else { return };
    let path = lockscreen_state_file();
    if !path.parent().is_some_and(|d| d.is_dir()) {
        return;
    }
    let fallback_path = kvarts_config::packages::data_home().join("kvarts/builtin/lockscreen/kvarts/Main.qml");
    let fallback_url = if fallback_path.is_file() {
        format!("file://{}", fallback_path.display())
    } else {
        String::new()
    };
    let i18n = kvarts_config::i18n::current().to_json();
    let messages = i18n.get("messages").cloned().unwrap_or_else(|| serde_json::json!({}));
    let text = lockscreen_state_js(values, &fallback_url, &messages);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    let tmp = path.with_extension("js.part");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
        eprintln!("kvarts-configd: cannot write {}: {e}", path.display());
    }
}

/// What pictures drawn inside KWin (the Alt+Tab switcher) read instead of asking this daemon: KWin has no Quickshell
/// and its QML may read settings files only. Two JSON texts in an INI: the look, and the translations.
/// Only what a picture needs: no other settings.
fn kwin_look_ini(values: &serde_json::Value, i18n: &serde_json::Value) -> String {
    let look: serde_json::Map<_, _> =
        ["theme", "style", "anim", "wm"].iter().filter_map(|k| Some((k.to_string(), values.get(k)?.clone()))).collect();
    let quote = |v: String| format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    format!("[General]\nlook={}\nwords={}\n", quote(serde_json::Value::Object(look).to_string()), quote(i18n.to_string()))
}

fn write_kwin_look(e: &ConfigEvent) {
    let ConfigEvent::Snapshot { values, .. } = e else { return };
    let path = kvarts_ipc::runtime_dir().join("kwin-look.ini");
    let text = kwin_look_ini(values, &kvarts_config::i18n::current().to_json());
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    let tmp = path.with_extension("ini.part");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
        eprintln!("kvarts-configd: cannot write {}: {e}", path.display());
    }
}

/// What the KWin effect `kwin/glass` draws behind our own windows; the format is in the head of its source. Our windows say
/// where their plates are by themselves (the blur region of each), so here is only what the plates are made of.
/// The tint is left out: the shell paints it over the glass itself.
fn glass_json(values: &serde_json::Value) -> serde_json::Value {
    let num = |p: &str, or: f64| values.pointer(p).and_then(|v| v.as_f64()).unwrap_or(or);
    let is = |p: &str| values.pointer(p).and_then(|v| v.as_bool()).unwrap_or(false);
    // the panel says in its manifest that it turns its colours; every monitor may have one of its own
    let turns_light = |v: &serde_json::Value| v.pointer("/slots/panel/turns_light").and_then(|v| v.as_bool()).unwrap_or(false);
    let screens = values.get("screens").and_then(|v| v.as_object()).into_iter().flat_map(|o| o.values());
    let turns = turns_light(values) && screens.filter_map(|s| s.get("values")).all(turns_light) && !is("/theme/light") && !is("/general/less_transparency");
    let of_glass = ["kind", "blur", "refraction", "edge", "dim", "saturation", "rim", "shadow", "spill", "depth"];
    let made_of = |m: &serde_json::Value| -> serde_json::Map<String, serde_json::Value> { of_glass.iter().filter_map(|k| Some((k.to_string(), m.get(k)?.clone()))).collect() };
    // a window in hand (kwin/motion) is made of what the menus are, and of Liquid Glass's where those are not glass
    let menu = values.pointer("/style/material/menu").filter(|m| matches!(m["kind"].as_str(), Some("glass" | "frosted")));
    let mut dragged = made_of(&menu.cloned().unwrap_or_else(|| kvarts_config::style::liquid_menu(values.pointer("/theme/transparency"))));
    dragged.remove("shadow"); // a window casts its own
    let mut materials = serde_json::Map::new();
    for name in kvarts_config::style::MATERIALS {
        let Some(m) = values.pointer(&format!("/style/material/{name}")) else { continue };
        let mut out = made_of(m);
        // light glass needs a panel that turns its colours with it, and a light theme has nothing to turn
        if name == "panel" && turns {
            out.extend(m.get("flip").map(|v| ("flip".to_string(), v.clone())));
        }
        materials.insert(name.into(), out.into());
    }
    // the names of our layers (`WlrLayershell.namespace`) and what most of each is made of
    let surfaces: serde_json::Map<_, _> = [
        ("dock", "panel"), ("kvarts-dock", "panel"), ("kvarts-launcher", "menu"), ("kvarts-overview", "popup"), ("kvarts-polkit", "window"),
        ("kvarts-recorder", "menu"), ("kvarts-session-menu", "menu"), ("kvarts-shortcuts", "popup"), ("kvarts-looks", "menu"),
        ("kvarts-screen-pick", "menu"), ("kvarts-shot-editor", "menu"), ("utility", "notice"), ("on-screen-display", "notice"),
        ("tooltip", "menu"), ("splash", "panel"),
    ].iter().map(|(scope, m)| (scope.to_string(), serde_json::json!({ "material": m }))).collect();
    let moving = values.pointer("/anim/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    serde_json::json!({
        "off": values.pointer("/general/less_transparency") == Some(&serde_json::json!(true)),
        "cut": num("/theme/shape/cut", 0.0) != 0.0,
        "continuous": num("/theme/shape/continuous", 0.0) != 0.0,
        "fade": if moving { (260.0 * num("/anim/scale", 1.0)).round() } else { 0.0 },
        "materials": materials,
        "dragged": dragged,
        "popups": { "material": "menu" },
        "windows": { "material": "window" },
        "surfaces": surfaces,
    })
}

fn write_glass(e: &ConfigEvent) {
    let ConfigEvent::Snapshot { values, .. } = e else { return };
    let path = kvarts_ipc::runtime_dir().join("glass.json");
    let text = glass_json(values).to_string();
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    let tmp = path.with_extension("json.part");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
        eprintln!("kvarts-configd: cannot write {}: {e}", path.display());
    }
}

fn i18n_file() -> std::path::PathBuf {
    kvarts_ipc::runtime_dir().join("i18n.json")
}

/// what has to run after `old` became `new`: (the key, the command), each command once
fn changes((old, old_themes): (&Store, &Themes), (new, themes): (&Store, &Themes), reg: &Registry) -> Vec<(String, String)> {
    let (lo, ln) = (lookup(old, reg, old_themes), lookup(new, reg, themes));
    let mut ran = std::collections::HashSet::new();
    let mut out = Vec::new();
    for f in reg.fields() {
        let Some(t) = &f.apply else { continue };
        if f.transient || f.kind == kvarts_config::Kind::Action {
            continue;
        }
        // another profile that says nothing about the volume or a radio does not ask for the default one
        if f.device && old.profile != new.profile && new.get(&f.key).is_none() && themes.default_of(&|k| new.get(k), &f.key).is_none() {
            continue;
        }
        let (Some(a), Some(b)) = (lo(&f.key).or(Some(serde_json::Value::Null)), ln(&f.key)) else { continue };
        let (ca, cb) = (kvarts_config::apply::render(t, &a, &lo), kvarts_config::apply::render(t, &b, &ln));
        if ca != cb && ran.insert(cb.clone()) {
            out.push((f.key.clone(), cb));
        }
    }
    out
}

/// effective values, plus `palette.<token>` / `shape.<x>` / `font.<x>` = the resolved theme colour, shape, font, and
/// `style.<key>` = a value of the style of the parts (colours as `#rrggbbaa`), `style` = all of them in one word
fn lookup<'a>(st: &'a Store, reg: &'a Registry, themes: &'a Themes) -> impl Fn(&str) -> Option<serde_json::Value> + 'a {
    move |k: &str| {
        if let Some(tok) = k.strip_prefix("palette.") {
            return Some(serde_json::Value::String(themes.resolve(st).color(tok).to_string()));
        }
        if let Some(tok) = k.strip_prefix("shape.") {
            return themes.resolve(st).shape.get(tok).map(|v| serde_json::json!(v));
        }
        if let Some(tok) = k.strip_prefix("font.") {
            return themes.resolve(st).fonts.get(tok).map(|v| serde_json::json!(v));
        }
        if k == "style" {
            return Some(serde_json::json!(themes.style_with(&|k| st.look(k), &themes.resolve(st)).to_line()));
        }
        if let Some(key) = k.strip_prefix("style.") {
            return themes.style_with(&|k| st.look(k), &themes.resolve(st)).get(key).cloned();
        }
        st.effective(reg, themes, k)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    kvarts_ipc::ensure_free("config")?;
    let (events, _) = broadcast::channel(16);
    // before the first snapshot: the shell reads the profile's own files once it has one
    kvarts_config::store::migrate_layout(&kvarts_config::store::config_dir(), &kvarts_config::packages::data_home());
    let core = Arc::new(Core {
        installed: RwLock::new(Arc::new(Installed::load())),
        store: Mutex::new(Store::load()),
        monitors: Mutex::new(kvarts_config::monitors::connected()),
        events: events.clone(),
        preview: Default::default(),
        loaded: Default::default(),
        cached_values: Default::default(),
    });
    *core.loaded.lock().unwrap() = core.store.lock().unwrap().mtime();
    let mut look = kvarts_config::rice::stamp();
    {
        let i = core.installed();
        let st = core.store.lock().unwrap();
        let mons: Vec<String> = core.monitors.lock().unwrap().iter().map(|m| format!("{}={}", m.connector, m.id)).collect();
        eprintln!("kvarts-configd: {} pages, {} themes, {} rices, profile \"{}\" ({}), monitors {}", i.reg.pages.len(), i.themes.list.len(), i.themes.rices.list.len(), st.profile, st.path.display(), mons.join(" "));
    }

    report_rice(&core.installed(), &core.store.lock().unwrap());
    let initial = core.snapshot();
    write_grants(&initial);
    core.sync_i18n(false);
    write_lockscreen_state(&initial);
    write_kwin_look(&initial);
    write_glass(&initial);
    portal::spawn(core.clone());
    // a file left by the daemon before an update may miss the new strings, though the language is the same
    if let Err(e) = kvarts_config::i18n::write_json(&i18n_file()) {
        eprintln!("kvarts-configd: cannot write {}: {e}", i18n_file().display());
    }
    map_pointers();

    // session start: re-apply every stored setting that has an `apply` command
    {
        let st = core.store.lock().unwrap();
        let i = core.installed();
        let look = i.themes.defaults(&|k| st.get(k));
        let stored = |k: &str| st.get(k).is_some() || look.contains_key(k);
        let get = lookup(&st, &i.reg, &i.themes);
        kvarts_config::apply::run_all(&i.reg, &stored, &get);
        let layouts = i.reg.field("keyboard.layouts").filter(|f| !stored(&f.key));
        first_choices(layouts.and_then(|f| Some(kvarts_config::apply::render(f.apply.as_ref()?, &get(&f.key)?, &get))));
    }

    // file watcher: inotify on the folders that hold what the store reads wakes the loop at once (debounced);
    // a slow poll remains as a fallback (editors that replace folders, network homes). Monitors are
    // re-read when KWin rewrote its output config, and at least every 5 s (hot-plug).
    let c = core.clone();
    let wake = Arc::new(tokio::sync::Notify::new());
    let watched: Arc<Mutex<Vec<std::path::PathBuf>>> = Arc::new(Mutex::new(vec![]));
    spawn_inotify(watched.clone(), wake.clone());
    let rewake = wake.clone();
    tokio::spawn(async move {
        let mut screens = screens_stamp();
        let mut disabled = kvarts_config::disabled::mtime();
        let mut slow = std::time::Instant::now();
        loop {
            {
                let st = c.store.lock().unwrap();
                let mut w = vec![st.dir.clone(), st.path.with_file_name("monitors")];
                w.extend(st.path.parent().map(|p| p.to_path_buf()));
                w.extend(kvarts_config::disabled::path().parent().map(|p| p.to_path_buf()));
                if let Some(h) = screens_dir() {
                    w.push(h);
                }
                w.push(kvarts_config::palette::shown_dir());
                w.extend(look.iter().filter(|(p, _)| p.is_dir()).map(|(p, _)| p.clone()));
                *watched.lock().unwrap() = w;
            }
            tokio::select! {
                _ = wake.notified() => tokio::time::sleep(Duration::from_millis(80)).await,
                _ = tokio::time::sleep(Duration::from_secs(15)) => {}
            }
            let mut changed = false;
            let mut reread = None;
            // a new wallpaper may have to be decoded for the theme's colours: here, while nobody waits for the store
            let ahead = {
                let st = c.store.lock().unwrap();
                (st.mtime() != *c.loaded.lock().unwrap()).then(|| st.clone())
            };
            if let Some(st) = ahead {
                c.installed().themes.resolve(&st.reload());
            }
            let old = {
                // read under the lock: a value set meanwhile would be lost
                let mut st = c.store.lock().unwrap();
                let stale = st.mtime() != *c.loaded.lock().unwrap();
                stale.then(|| std::mem::replace(&mut *st, Store::load()))
            };
            if let Some(old) = old {
                if old.profile != c.store.lock().unwrap().profile {
                    eprintln!("kvarts-configd: profile \"{}\"", c.store.lock().unwrap().profile);
                }
                c.apply_changes(&old);
                c.sync_i18n(false);
                // the new profile's files have other mtimes
                reread = Some(c.store.lock().unwrap().mtime());
                changed = true;
            }
            // a rice, a theme or a package was installed, removed or edited
            let now = kvarts_config::rice::stamp();
            if now != look {
                look = now;
                let new = Arc::new(Installed::load());
                let old = std::mem::replace(&mut *c.installed.write().unwrap(), new);
                let st = c.store.lock().unwrap().clone();
                c.apply_changes_from(&st, &old.themes);
                report_rice(&c.installed(), &st);
                changed = true;
            }
            // a package was switched off (kvarts-shelld) or enabled again (Settings, the notification): the slot's
            // choice resolves differently
            let d = kvarts_config::disabled::mtime();
            if d != disabled {
                disabled = d;
                eprintln!("kvarts-configd: the list of disabled packages changed");
                changed = true;
            }
            let s = screens_stamp();
            let screens_changed = s != screens;
            if screens_changed {
                screens = s;
                map_pointers();
            }
            if screens_changed || slow.elapsed() >= Duration::from_secs(30) {
                slow = std::time::Instant::now();
                c.sync_i18n(true);
                let mons = kvarts_config::monitors::connected();
                let mut cur = c.monitors.lock().unwrap();
                if *cur != mons {
                    *cur = mons;
                    let old = {
                        let mut st = c.store.lock().unwrap();
                        let old = st.clone();
                        st.set_connected(&cur);
                        old
                    };
                    c.apply_changes(&old);
                    changed = true;
                }
            }
            if changed {
                c.publish(reread);
            }
        }
    });

    let c = core.clone();
    let snapshot: kvarts_ipc::Snapshot<ConfigEvent> = Arc::new(move || c.snapshot());
    let c = core.clone();
    let wake = rewake.clone();
    let on_cmd: kvarts_ipc::OnCommandClient<ConfigCommand> = Arc::new(move |cmd, client| {
        // nothing below is for it: no write, no `apply`, no grants
        if let ConfigCommand::Preview(edits) = cmd {
            if c.set_preview(client, edits) {
                wake.notify_one();
            }
            return;
        }
        let (old, reread) = {
            let mut st = c.store.lock().unwrap();
            let old = st.clone();
            // a profile switch does not save the store, and reading here would hide the change from the watcher
            let caught_up = !matches!(cmd, ConfigCommand::Profile { .. }) && c.catch_up(&mut st);
            let monitor = |screen: &str| kvarts_config::monitors::id_of(screen, &c.monitors.lock().unwrap());
            let res = match &cmd {
                ConfigCommand::Set { key, value, screen: None } => Ok(st.set(key, value)),
                ConfigCommand::Set { key, value, screen: Some(s) } => st.set_monitor(&c.installed().reg, &monitor(s), key, value),
                ConfigCommand::Reset { key, screen: None } => Ok(st.remove(key)),
                ConfigCommand::Reset { key, screen: Some(s) } => Ok(st.remove_monitor(&monitor(s), key)),
                ConfigCommand::Preview(_) => return,
                // the watcher sees the `profile` file change and loads the profile
                ConfigCommand::Profile { name, copy_from } => {
                    if let Err(e) = kvarts_config::store::switch_profile(&st.dir, name, copy_from.as_deref()) {
                        eprintln!("kvarts-configd: profile {name}: {e:#}");
                    }
                    return;
                }
            };
            match res.and_then(|_| c.save(&st, &old)) {
                Ok(false) if !caught_up => return,
                Ok(_) => {}
                Err(e) => eprintln!("kvarts-configd: {e:#}"),
            }
            let stamp = *c.loaded.lock().unwrap();
            (old, caught_up.then_some(stamp))
        };
        // here and not in the file watcher: the store already holds the new value, so it sees no change
        c.apply_changes(&old);
        if reread.is_some() {
            c.sync_i18n(false);
        }
        c.publish(reread);
    });
    let c = core.clone();
    let on_gone: kvarts_ipc::OnGone = Arc::new(move |client| {
        if c.set_preview(client, ConfigPreview::default()) {
            rewake.notify_one();
        }
    });
    tokio::select! {
        // a slot may change settings (its own options), the system proxy only with "network"
        // and never previews: that is for Settings
        r = kvarts_ipc::serve_sessions("config", events, snapshot, on_cmd, on_gone, kvarts_ipc::Guard {
            command: |c| match c {
                ConfigCommand::Preview(_) => Some(kvarts_ipc::grants::NOT_FOR_SLOTS),
                ConfigCommand::Set { key, .. } | ConfigCommand::Reset { key, .. } if key.starts_with("proxy.") => Some("network"),
                // what is hidden from screen shares: a package must not quietly show it
                ConfigCommand::Set { key, .. } | ConfigCommand::Reset { key, .. } if key == "privacy" || key.starts_with("privacy.") => Some("privacy"),
                _ => None,
            },
            event: |e, _| Some(e),
        }) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-configd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// without --notify KWin keeps the old layouts until the next login
    #[test]
    fn the_keyboard_is_written_so_that_kwin_hears_it() {
        let script = include_str!("../../../scripts/kvarts-keyboard");
        let writes: Vec<&str> = script.lines().filter(|l| !l.starts_with('#') && l.contains("kwriteconfig6")).collect();
        assert!(!writes.is_empty() && writes.iter().all(|l| l.contains("--notify")), "{writes:?}");
    }

    #[test]
    fn only_a_written_entry_is_a_choice() {
        assert!(has_entry("[Layout]\nLayoutList=de,us\n", "LayoutList"));
        assert!(has_entry("[Libinput][1][2][Pad]\nTapToClick = true\n", "TapToClick"));
        assert!(!has_entry("[Layout]\nUse=false\nLayoutListOld=us\n", "LayoutList"));
    }

    #[test]
    fn no_code_of_a_rice_reaches_the_screens_without_a_loader() {
        let style = serde_json::json!({ "slider": { "code": "/r/Slider.qml", "track": 4 }, "button": { "code": "/r/B.qml" } });
        assert_eq!(parts_of_lockscreen(Some(&style)), serde_json::json!({ "slider": { "track": 4 }, "button": {} }));
        // nothing that draws those screens can load a part: they use none of the controls
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for dir in ["packages/lockscreen", "packages/greeter"] {
            let mut todo = vec![root.join(dir)];
            while let Some(p) = todo.pop() {
                if p.is_dir() {
                    todo.extend(std::fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
                } else if p.extension().is_some_and(|x| x == "qml") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    assert!(!text.contains("import Kvarts.Controls") && !text.contains("PartCode"), "{}", p.display());
                }
            }
        }
        // and the password window's process never says its parts may be drawn by others
        let shell = std::fs::read_to_string(root.join("shell/kvarts/shell.qml")).unwrap();
        assert!(shell.contains("property: \"allowed\"; value: !root.on(\"polkit\")"));
    }

    #[test]
    fn a_profile_that_says_nothing_leaves_the_devices_alone() {
        let dir = tmp("devices");
        let sdir = tmp("devices-schema");
        std::fs::write(
            sdir.join("00-dev.toml"),
            "[page]\nid = \"dev\"\ngroup = \"hardware\"\ntitle = \"Dev\"\n[[section]]\nid = \"s\"\ntitle = \"S\"\n[[section.field]]\nkey = \"dev.level\"\ndevice = true\nkind = \"slider\"\nmin = 0\nmax = 100\ndefault = 50\napply = \"echo {value}\"\ntitle = \"Level\"\n",
        )
        .unwrap();
        let reg = Registry::load_from(&[root().join("settings"), sdir.clone()]);
        let themes = Themes::load_from(&[root().join("themes")]);
        let mut old = Store::load_in(&dir);
        old.set("dev.level", &serde_json::json!(20));
        old.set("bluetooth.enabled", &serde_json::json!(false));
        old.save().unwrap();
        kvarts_config::store::switch_profile(&dir, "Work", None).unwrap();
        let mut new = Store::load_in(&dir);
        let keys = |a: &Store, b: &Store| changes((a, &themes), (b, &themes), &reg).into_iter().map(|c| c.0).collect::<Vec<_>>();
        assert!(!keys(&old, &new).iter().any(|k| k == "dev.level" || k == "bluetooth.enabled"), "{:?}", keys(&old, &new));
        new.set("dev.level", &serde_json::json!(80));
        assert!(keys(&old, &new).iter().any(|k| k == "dev.level"));
        // within one profile a reset still goes back to the default
        let reset = Store::load_in(&tmp("devices-reset"));
        assert!(keys(&old, &reset).iter().any(|k| k == "dev.level"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&sdir);
    }

    const BLUE_PNG: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 179, 57, 1, 0, 1, 158, 1, 35, 17, 33, 223, 23, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

    #[test]
    fn the_wallpapers_colours_are_previewed_and_reach_the_apply_commands() {
        use serde_json::json;
        let (c, mut rx) = core("wallpaper-colours");
        let picture = tmp("wallpaper-colours-picture").join("blue.png");
        std::fs::create_dir_all(picture.parent().unwrap()).unwrap();
        // the smallest PNG there is: one blue pixel
        std::fs::write(&picture, BLUE_PNG).unwrap();
        c.store.lock().unwrap().set("wallpaper.path", &json!(picture));
        let own = c.installed().themes.get("kvarts").colors["accent"].clone();
        c.set_preview(1, edits(&[("theme.wallpaper", json!("accent"))]));
        let accent = sent(&mut rx).values["theme.colors.accent"].clone();
        assert_ne!(accent, json!(own));
        let old = c.store.lock().unwrap().clone();
        let mut new = old.clone();
        new.set("theme.wallpaper", &json!("accent"));
        let i = c.installed();
        let run = changes((&old, &i.themes), (&new, &i.themes), &i.reg);
        assert!(run.iter().any(|(_, cmd)| cmd.contains(accent.as_str().unwrap())), "programs get the colour too: {run:?}");
    }

    #[test]
    fn lookup_resolves_theme_tokens_and_falls_back_to_effective_values() {
        let dir = tmp("lookup");
        let st = Store::load_in(&dir);
        let reg = Registry::load_from(&[root().join("settings")]);
        let themes = Themes::load_from(&[root().join("themes")]);
        let get = lookup(&st, &reg, &themes);
        let resolved = themes.resolve(&st);
        // a colour token: always a string, the resolved one
        let c = get("palette.accent").unwrap();
        assert_eq!(c, serde_json::Value::String(resolved.color("accent").to_string()));
        // an unknown colour token still answers (the theme falls back), shapes and fonts do not
        assert!(get("palette.no-such-token").unwrap().is_string());
        assert!(get("shape.no-such-shape").is_none());
        assert!(get("font.no-such-font").is_none());
        // shapes and fonts come from the theme
        if let Some((k, v)) = resolved.shape.iter().next() {
            assert_eq!(get(&format!("shape.{k}")).unwrap(), serde_json::json!(v));
        }
        if let Some((k, v)) = resolved.fonts.iter().next() {
            assert_eq!(get(&format!("font.{k}")).unwrap(), serde_json::json!(v));
        }
        // everything else is the effective setting; the prefix must be exact
        assert!(get("no.such.key").is_none());
        assert!(get("palettes.accent").is_none() || get("palettes.accent") == st.effective(&reg, &themes, "palettes.accent"));
    }

    #[test]
    fn the_glass_file_says_what_plates_are_made_of() {
        use serde_json::json;
        let mut values = json!({
            "style": { "material": { "panel": { "kind": "glass", "tint": "#80ffffff", "opacity": 0.5, "blur": 0.7, "radius": 1 } } },
            "theme": { "shape": { "cut": 1.0 } }, "anim": { "enabled": true, "scale": 0.5 }, "proxy": { "password": "secret" },
        });
        let g = glass_json(&values);
        assert_eq!(g["materials"], json!({ "panel": { "kind": "glass", "blur": 0.7 } }), "the tint is the shell's own");
        // menus that are not glass: a window in hand is made of Liquid Glass's, which the transparency of glass thins too
        let dense = g["dragged"]["blur"].as_f64().unwrap();
        assert_eq!((&g["dragged"]["kind"], g["dragged"].get("shadow")), (&json!("glass"), None));
        values["theme"]["transparency"] = json!(100);
        assert!(glass_json(&values)["dragged"]["blur"].as_f64().unwrap() < dense);
        values["style"]["material"]["menu"] = json!({ "kind": "frosted", "blur": 0.4, "shadow": 0.3 });
        assert_eq!(glass_json(&values)["dragged"], json!({ "kind": "frosted", "blur": 0.4 }));
        assert_eq!((&g["off"], &g["cut"], &g["fade"]), (&json!(false), &json!(true), &json!(130.0)));
        assert_eq!(g["continuous"], json!(false));
        values["theme"]["shape"]["continuous"] = json!(1.0);
        assert_eq!(glass_json(&values)["continuous"], json!(true));
        assert_eq!(g["surfaces"]["dock"]["material"], "panel");
        assert!(!g.to_string().contains("secret"));
        // only over a dark theme, and only for the taskbar that turns its colours
        values["style"]["material"]["panel"]["flip"] = json!(0.5);
        let flip = |v: &serde_json::Value| glass_json(v)["materials"]["panel"].get("flip").cloned();
        assert_eq!(flip(&values), None);
        values["slots"] = json!({ "panel": { "turns_light": false } });
        assert_eq!(flip(&values), None);
        values["slots"]["panel"]["turns_light"] = json!(true);
        assert_eq!(flip(&values), Some(json!(0.5)));
        values["screens"] = json!({ "DP-2": { "values": { "slots": { "panel": { "turns_light": false } } } } });
        assert_eq!(flip(&values), None, "another monitor has a panel that does not turn");
        values["screens"]["DP-2"]["values"]["slots"]["panel"]["turns_light"] = json!(true);
        assert_eq!(flip(&values), Some(json!(0.5)));
        values["theme"]["light"] = json!(true);
        assert_eq!(flip(&values), None);
        values["general"] = json!({ "less_transparency": true });
        values["anim"]["enabled"] = json!(false);
        let g = glass_json(&values);
        assert_eq!((&g["off"], &g["fade"]), (&json!(true), &json!(0.0)));
    }

    #[test]
    fn kwin_gets_the_look_and_the_words_and_nothing_else() {
        let values = serde_json::json!({ "theme": { "fonts": { "ui": "A \"B\" \\ C" } }, "anim": { "scale": 1 }, "wm": { "x": 2 }, "proxy": { "password": "secret" } });
        let ini = kwin_look_ini(&values, &serde_json::json!({ "lang": "ru", "messages": { "Windows": "Окна\nещё" } }));
        assert!(!ini.contains("secret"));
        assert_eq!(ini.lines().count(), 3, "every value stays on its line");
        // undo the quoting the way QSettings does
        let read = |key: &str| {
            let v = ini.lines().find_map(|l| l.strip_prefix(&format!("{key}=\""))).unwrap().strip_suffix('"').unwrap();
            let mut out = String::new();
            let mut c = v.chars();
            while let Some(ch) = c.next() {
                out.push(if ch == '\\' { c.next().unwrap() } else { ch });
            }
            serde_json::from_str::<serde_json::Value>(&out).unwrap()
        };
        assert_eq!(read("look"), serde_json::json!({ "theme": values["theme"], "anim": values["anim"], "wm": values["wm"] }));
        assert_eq!(read("words")["messages"]["Windows"], "Окна\nещё");
    }

    #[test]
    fn a_set_value_is_what_lookup_answers() {
        let dir = tmp("set");
        let mut st = Store::load_in(&dir);
        let reg = Registry::load_from(&[root().join("settings")]);
        let themes = Themes::load_from(&[root().join("themes")]);
        let key = "theme";
        st.set(key, &serde_json::json!("default"));
        let get = lookup(&st, &reg, &themes);
        assert_eq!(get(key), st.effective(&reg, &themes, key));
    }

    #[test]
    fn write_grants_writes_atomically_and_only_when_changed() {
        // the runtime folder is per process; no other test of this crate sets it
        let dir = tmp("grants");
        unsafe { std::env::set_var("KVARTS_RUNTIME_DIR", &dir) };
        let ev = ConfigEvent::Snapshot { values: serde_json::json!({}), preview: Default::default() };
        let file = kvarts_ipc::grants::file();
        assert_eq!(file, dir.join("grants.json"));
        write_grants(&ev);
        let first = std::fs::read_to_string(&file).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&first).unwrap().is_object());
        assert!(!file.with_extension("json.part").exists());
        // unchanged text: the file is left alone
        let t0 = std::fs::metadata(&file).unwrap().modified().unwrap();
        write_grants(&ev);
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), t0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
        // stale content is replaced
        std::fs::write(&file, "stale").unwrap();
        write_grants(&ev);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
    }

    fn core(name: &str) -> (Core, broadcast::Receiver<ConfigEvent>) {
        let dir = tmp(name);
        let store = Store::load_in(&dir);
        let (events, rx) = broadcast::channel(16);
        let core = Core {
            installed: RwLock::new(Arc::new(Installed { reg: Registry::load_from(&[root().join("settings")]), themes: Themes::load_from(&[root().join("themes")]) })),
            loaded: Mutex::new(store.mtime()),
            store: Mutex::new(store),
            monitors: Mutex::new(vec![]),
            events,
            preview: Default::default(),
            cached_values: Default::default(),
        };
        (core, rx)
    }

    fn edits(pairs: &[(&str, serde_json::Value)]) -> ConfigPreview {
        ConfigPreview { values: pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), monitors: Default::default() }
    }

    fn sent(rx: &mut broadcast::Receiver<ConfigEvent>) -> ConfigPreview {
        match rx.try_recv().unwrap() {
            ConfigEvent::Preview(p) => p,
            e => panic!("not a preview: {e:?}"),
        }
    }

    #[test]
    fn a_preview_is_sent_on_and_never_written() {
        use serde_json::json;
        let (c, mut rx) = core("preview");
        assert!(!c.set_preview(1, edits(&[("theme.colors.accent", json!("#123456")), ("general.clock24", json!(false)), ("sound.volume", json!(10)), ("slot.panel", json!("x"))])));
        let p = sent(&mut rx);
        assert_eq!(p.values.keys().collect::<Vec<_>>(), ["general.clock24", "style", "theme.colors.accent"]);
        // the parts are drawn in the new colour too
        assert_eq!(p.values["style"]["slider"]["fill"], json!("#ff123456"));
        assert_eq!(p.values["theme.colors.accent"], json!("#123456"));
        // nothing on disk, the stored values as they were
        let st = c.store.lock().unwrap();
        assert!(st.get("general.clock24").is_none() && !st.path.exists());
        drop(st);
        // a client that joins now gets it with the snapshot
        let ConfigEvent::Snapshot { values, preview } = c.snapshot() else { panic!() };
        assert_eq!(preview, p);
        assert_ne!(values["theme"]["colors"]["accent"], json!("#123456"));
        // the same again is not news
        c.set_preview(1, edits(&[("theme.colors.accent", json!("#123456")), ("general.clock24", json!(false))]));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_cleared_theme_colour_is_previewed_as_the_themes_own() {
        use serde_json::json;
        let (c, mut rx) = core("preview-theme");
        let own = c.installed().themes.resolve(&c.store.lock().unwrap()).color("accent").to_string();
        c.store.lock().unwrap().set("theme.colors.accent", &json!("#000001"));
        c.set_preview(1, edits(&[("theme.colors.accent", json!(""))]));
        assert_eq!(sent(&mut rx).values["theme.colors.accent"], json!(own));
    }

    #[test]
    fn a_command_that_changes_nothing_writes_nothing() {
        use serde_json::json;
        let (c, _rx) = core("save-same");
        let set = |v: i64| {
            let mut st = c.store.lock().unwrap();
            let old = st.clone();
            st.set("record.bitrate", &json!(v));
            c.save(&st, &old).unwrap()
        };
        let stale = || c.store.lock().unwrap().mtime() != *c.loaded.lock().unwrap();
        assert!(set(5) && !stale(), "our own write is not read again");
        assert!(!set(5));
        assert!(set(10) && !stale());
        // somebody else wrote the file: it stays news, also after a write of ours
        let path = c.store.lock().unwrap().path.clone();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(9)).unwrap();
        assert!(stale() && set(10) && stale());
    }

    #[test]
    fn only_its_sender_drops_a_preview() {
        use serde_json::json;
        let (c, mut rx) = core("preview-owner");
        c.set_preview(1, edits(&[("general.clock24", json!(false))]));
        sent(&mut rx);
        // another connection closes, or sends nothing
        assert!(!c.set_preview(2, ConfigPreview::default()));
        assert!(rx.try_recv().is_err());
        assert!(!c.set_preview(1, ConfigPreview::default()));
        assert!(sent(&mut rx).is_empty());
    }

    #[test]
    fn after_a_save_the_preview_stays_until_the_files_are_read() {
        use serde_json::json;
        let (c, mut rx) = core("preview-save");
        c.set_preview(1, edits(&[("general.clock24", json!(false))]));
        sent(&mut rx);
        // Settings writes the file itself, then drops the preview before the watcher has looked
        let mut saved = c.store.lock().unwrap().clone();
        saved.set("general.clock24", &json!(false));
        saved.save().unwrap();
        assert!(c.set_preview(1, ConfigPreview::default()));
        assert!(rx.try_recv().is_err());
        // the watcher's part: the new values and the end of the preview in one event
        let fresh = Store::load_in(&saved.dir);
        let stamp = fresh.mtime();
        *c.store.lock().unwrap() = fresh;
        c.publish(Some(stamp));
        let ConfigEvent::Snapshot { values, preview } = rx.try_recv().unwrap() else { panic!("not a snapshot") };
        assert!(preview.is_empty());
        assert_eq!(values["general"]["clock24"], json!(false));
    }

    #[test]
    fn a_monitor_preview_keeps_only_what_may_differ_per_monitor() {
        use serde_json::json;
        let (c, mut rx) = core("preview-monitor");
        let i = c.installed();
        let Some(key) = i.reg.fields().find(|f| f.per_monitor() && kvarts_config::preview::allowed(&i.reg, &f.key)).map(|f| f.key.clone()) else { return };
        let own = [(key.clone(), serde_json::Value::Null), ("general.clock24".to_string(), json!(false))];
        c.set_preview(1, ConfigPreview { values: Default::default(), monitors: [("MON".to_string(), own.into_iter().collect())].into() });
        let p = sent(&mut rx);
        assert_eq!(p.monitors["MON"].keys().collect::<Vec<_>>(), [&key]);
    }

    #[test]
    fn the_i18n_file_sits_in_the_runtime_folder() {
        assert_eq!(i18n_file().file_name().unwrap(), "i18n.json");
    }

    #[test]
    fn lockscreen_state_js_exports_only_public_fields() {
        use serde_json::json;
        let values = json!({
            "slots": { "lockscreen": { "file": "file:///pkg/Main.qml" } },
            "theme": { "colors": { "ink": "#ffffff" } },
            "lockscreen": { "kvarts": { "clock": true } },
            "proxy": { "password": "secret" },
        });
        let js = lockscreen_state_js(&values, "file:///builtin/Main.qml", &json!({ "Password": "Пароль" }));
        assert!(js.starts_with(".pragma library\nvar data = "));
        assert!(js.contains("file:///pkg/Main.qml"));
        assert!(js.contains("file:///builtin/Main.qml"));
        assert!(js.contains("Пароль"));
        assert!(!js.contains("secret"));
        assert!(!js.contains("proxy"));
    }
}
