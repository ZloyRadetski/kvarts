//! The slot registry: which roles a package can fill (`slots.toml` in the platform), and the choice
//! of one package per slot.
//!
//! * `slot.<id>` (`slot.panel`, `slot.launcher`, `slot.notifications`, `slot.decoration`) holds the
//!   id of the chosen package; per monitor where the slot says `scope = "monitor"`. The animation
//!   slot is chosen per event by `anim.<event>`.
//! * `resolve` turns a choice into the file the shell loads. A package that does not run (API outside
//!   `MIN_API..=API`, broken manifest, wrong slot, no such file, not installed) is not used: the
//!   slot's default package is, and the reason is recorded, to be shown to the user.
//!
//! The registry is `slots.toml`, found in `$KVARTS_SLOTS`, `$XDG_DATA_HOME/kvarts/`, the system data
//! dirs; a copy is built into the binary, so there is always one.
use crate::manifest::{Manifest, Problem};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

const BUILTIN: &str = include_str!("../../../slots.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Instances {
    #[default]
    One,
    Monitor,
    Event,
    Many,
}

/// where the host puts the window of a one-instance slot
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// the screen under the pointer when the window opens
    Pointer,
    /// the first screen
    #[default]
    First,
    /// a real KWin window: the host gives it no screen
    Window,
}

impl Place {
    pub fn as_str(self) -> &'static str {
        match self {
            Place::Pointer => "pointer",
            Place::First => "first",
            Place::Window => "window",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Slot {
    pub id: String,
    /// folder kind: `panels`, `launchers` …
    pub kind: String,
    /// what the slot loads from the package folder
    pub file: String,
    /// package used when the choice cannot run (empty for slots that are not chosen)
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub instances: Instances,
    /// `"monitor"`: the choice may differ per monitor
    #[serde(default)]
    pub scope: Option<String>,
    key: Option<String>,
    publish: Option<String>,
    #[serde(default = "yes")]
    pub resolve: bool,
    /// the animation events the packages of this slot play; they may offer `anim.<event>…` in their settings
    #[serde(default)]
    pub animations: Vec<String>,
    /// the slot is a popup window with this name (shortcut name, state in kvarts-shelld); at most one is open
    #[serde(default)]
    pub popup: Option<String>,
    /// the slot runs as its own `kvarts-slot@<id>.service`
    #[serde(default)]
    pub process: bool,
    /// KWin's "close window" (Super + middle click) reaches every layer window. `true` = for this slot it means
    /// "dismiss" (notifications are cleared, a popup is closed); `false` (default) = the window is built anew.
    /// Only this trusted list says so, a package cannot make itself unclosable or closable.
    #[serde(default)]
    pub closable: bool,
    /// where the host puts the window of a one-instance slot
    #[serde(default)]
    pub place: Place,
}

fn yes() -> bool {
    true
}

impl Slot {
    /// the setting that holds the choice (`{event}` is left in for per-event slots)
    pub fn key(&self) -> String {
        self.key.clone().unwrap_or_else(|| format!("slot.{}", self.id))
    }
    fn publish_at(&self) -> String {
        self.publish.clone().unwrap_or_else(|| format!("pkg.{}", self.id))
    }
    pub fn per_monitor(&self) -> bool {
        self.scope.as_deref() == Some("monitor")
    }
}

#[derive(Debug, Clone, Deserialize)]
struct File {
    #[serde(default)]
    slot: Vec<Slot>,
}

#[derive(Debug, Clone, Default)]
pub struct Slots {
    pub list: Vec<Slot>,
}

pub fn file_path() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("KVARTS_SLOTS") {
        return vec![p.into()];
    }
    let mut v = vec![crate::packages::data_home().join("kvarts/slots.toml")];
    for d in std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':').filter(|d| !d.is_empty()) {
        v.push(Path::new(d).join("kvarts/slots.toml"));
    }
    v
}

impl Slots {
    pub fn parse(text: &str) -> Result<Slots, toml::de::Error> {
        Ok(Slots { list: toml::from_str::<File>(text)?.slot })
    }

    /// `slots.toml` of the platform; the built-in copy when none is installed or it does not parse
    pub fn load() -> Slots {
        for f in file_path() {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            match Self::parse(&text) {
                Ok(s) => return s,
                Err(e) => eprintln!("kvarts-config: {}: {e}", f.display()),
            }
        }
        Self::parse(BUILTIN).expect("built-in slots.toml")
    }

    /// the copy built into the binary
    pub fn builtin() -> Slots {
        Self::parse(BUILTIN).expect("built-in slots.toml")
    }

    pub fn get(&self, id: &str) -> Option<&Slot> {
        self.list.iter().find(|s| s.id == id)
    }
    /// the slot that is the popup `name`
    pub fn by_popup(&self, name: &str) -> Option<&Slot> {
        self.list.iter().find(|s| s.popup.as_deref() == Some(name))
    }
    /// the names of all popups
    pub fn popups(&self) -> Vec<String> {
        self.list.iter().filter_map(|s| s.popup.clone()).collect()
    }
    /// the ids of the slots that run as `kvarts-slot@<id>.service`
    pub fn processes(&self) -> Vec<String> {
        self.list.iter().filter(|s| s.process).map(|s| s.id.clone()).collect()
    }
    /// what the QML host needs to start the one-instance package slots: `[{id, kind, default, place, popup, closable}]`
    /// (published as `shell.slots`)
    pub fn host_table(&self) -> Json {
        Json::Array(
            self.list
                .iter()
                .filter(|s| s.process && s.instances == Instances::One)
                .map(|s| json!({ "id": s.id, "kind": s.kind, "default": s.default, "place": s.place.as_str(), "closable": s.closable, "popup": s.popup.clone().unwrap_or_default() }))
                .collect(),
        )
    }
    pub fn by_kind(&self, kind: &str) -> Option<&Slot> {
        self.list.iter().find(|s| s.kind == kind)
    }
}

/// The result of choosing a package for a slot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolved {
    /// the package that is used ("" when not even the default exists)
    pub package: String,
    /// its file the slot loads
    pub file: Option<PathBuf>,
    /// the chosen package that could not run ("" when the choice runs)
    pub fallback_from: String,
    /// why (in the user's language)
    pub reason: String,
    /// the chosen package was switched off at run time (crashes, hangs, load errors: `disabled.rs`), not
    /// unable to run by itself; Settings offers "Enable again"
    pub disabled: bool,
    /// `turns_light` of its manifest
    pub turns_light: bool,
}

impl Resolved {
    pub fn url(&self) -> String {
        self.file.as_ref().map(|f| format!("file://{}", f.display())).unwrap_or_default()
    }
    fn with_manifest(mut self) -> Self {
        self.turns_light = self.file.as_deref().and_then(|f| f.parent()).and_then(Manifest::read).is_some_and(|m| m.turns_light);
        self
    }
    /// what configd publishes under `slots.<id>`
    pub fn json(&self) -> Json {
        json!({ "package": self.package, "file": self.url(), "fallback_from": self.fallback_from, "reason": self.reason, "disabled": self.disabled, "turns_light": self.turns_light })
    }
}

/// A runnable package `id` of a slot, looking through `roots` in order (user folder first), or why not.
/// A copy that cannot run is skipped for the next root; the reason of the first one is returned if none runs.
fn find_in(roots: &[PathBuf], slot: &Slot, id: &str, lang: &str) -> Result<PathBuf, String> {
    let t = crate::i18n::catalog(lang);
    if !Manifest::valid_id(id) {
        return Err(crate::i18n::fill(&t.tr("bad package id \"{id}\""), &[("id", &id)]));
    }
    let mut why: Option<String> = None;
    for dir in roots.iter().map(|r| r.join(id)) {
        let Some(m) = Manifest::read(&dir) else { continue };
        let problem: Option<Problem> = m.problem(&slot.kind);
        match problem {
            Some(p) => {
                why.get_or_insert_with(|| p.text(lang));
            }
            None if dir.join(&slot.file).is_file() => return Ok(dir.join(&slot.file)),
            None => {
                why.get_or_insert_with(|| crate::i18n::fill(&t.tr("has no {file}"), &[("file", &slot.file)]));
            }
        }
    }
    Err(why.unwrap_or_else(|| t.tr("is not installed")))
}

/// Choose the package `id` for `slot`, looking in `roots`; falls back to the slot's default.
pub fn resolve_in(roots: &[PathBuf], slot: &Slot, id: &str, lang: &str) -> Resolved {
    let id = if id.is_empty() { slot.default.as_str() } else { id };
    match find_in(roots, slot, id, lang) {
        Ok(file) => Resolved { package: id.into(), file: Some(file), ..Default::default() }.with_manifest(),
        Err(reason) if id != slot.default => {
            let file = find_in(roots, slot, &slot.default, lang).ok();
            Resolved { package: if file.is_some() { slot.default.clone() } else { String::new() }, file, fallback_from: id.into(), reason, ..Default::default() }.with_manifest()
        }
        // the default itself does not run: nothing better to offer
        Err(reason) => Resolved { package: String::new(), file: None, fallback_from: id.into(), reason, ..Default::default() },
    }
}

/// `resolve_in` over the installed packages of the slot's kind
pub fn resolve(slot: &Slot, id: &str) -> Resolved {
    let roots: Vec<PathBuf> = crate::packages::roots(&slot.kind).into_iter().map(|(r, _)| r).collect();
    let lang = crate::i18n::current().lang.clone();
    let chosen = if id.is_empty() { slot.default.as_str() } else { id };
    // a package that crashed or did not load was switched off (disabled.rs): the default runs instead
    if chosen != slot.default {
        if let Some(why) = crate::disabled::get(&slot.id, chosen) {
            let mut r = resolve_in(&roots, slot, &slot.default, &lang);
            (r.fallback_from, r.reason, r.disabled) = (chosen.into(), why, true);
            return r;
        }
    }
    resolve_in(&roots, slot, id, &lang)
}

fn lookup<'a>(v: &'a Json, key: &str) -> &'a Json {
    key.split('.').fold(v, |cur, p| &cur[p])
}

fn put(root: &mut serde_json::Map<String, Json>, path: &str, val: Json) {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop().unwrap_or_default();
    let mut cur = root;
    for p in parts {
        let node = cur.entry(p.to_string()).or_insert_with(|| json!({}));
        // a value where a folder of keys is needed is replaced by an empty object
        if !node.is_object() {
            *node = json!({});
        }
        let Some(m) = node.as_object_mut() else { return };
        cur = m;
    }
    cur.insert(last.to_string(), val);
}

#[cfg(test)]
mod put_tests {
    use super::*;

    #[test]
    fn put_replaces_a_non_object_node() {
        let mut r = serde_json::Map::new();
        put(&mut r, "a", json!(1));
        put(&mut r, "a.b", json!(2));
        assert_eq!(Json::Object(r), json!({ "a": { "b": 2 } }));
    }
}

/// Resolve every slot for the effective values `v`. Returns
/// `(pkg, slots, parts, widgets)`: `pkg.<id>` = file URL (`pkg.fx.<event>` for animations), `slots.<id>` = the
/// `Resolved` json, `parts.<id>` = file URL of every runnable panel-part package, `widgets.<id>` = `{url, name, options}` of
/// every runnable desktop widget.
pub fn resolve_all(slots: &Slots, v: &Json) -> (Json, Json, Json, Json) {
    resolve_inner(slots, v, true)
}

/// Resolve per-monitor slots only (`Instances::One | Monitor | Event`), skipping global `Instances::Many`
/// directory scans (`parts`, `widgets`, `extensions`) that do not vary per monitor.
pub fn resolve_monitor(slots: &Slots, v: &Json) -> (Json, Json) {
    let (pkg, info, _, _) = resolve_inner(slots, v, false);
    (pkg, info)
}

fn resolve_inner(slots: &Slots, v: &Json, include_many: bool) -> (Json, Json, Json, Json) {
    let mut pkg = serde_json::Map::new();
    let mut info = serde_json::Map::new();
    let mut parts = serde_json::Map::new();
    let mut widgets = serde_json::Map::new();
    for slot in slots.list.iter().filter(|s| s.resolve) {
        match slot.instances {
            Instances::Many => {
                if !include_many || slot.id == "extension" {
                    continue;
                }
                // not chosen: every installed package that runs is available by id; the others are listed with the reason
                let lang = crate::i18n::current().lang.clone();
                let mut broken = serde_json::Map::new();
                for (id, dir, _) in crate::packages::list(&slot.kind) {
                    let r = resolve_in(&[dir.parent().map(Path::to_path_buf).unwrap_or_default()], slot, &id, &lang);
                    match r.file {
                        // a widget is also offered by name in the desktop's "add" bar
                        Some(_) if slot.id == "widget" => {
                            let name = crate::manifest::Manifest::read(&dir).map(|m| m.name.get(&lang).to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
                            let options = crate::schema::WidgetOptions::read(&dir).json(&lang);
                            widgets.insert(id.clone(), json!({ "url": r.url(), "name": name, "options": options }));
                        }
                        Some(_) => {
                            parts.insert(id.clone(), json!(r.url()));
                        }
                        None => {
                            broken.insert(id.clone(), r.json());
                        }
                    }
                }
                info.insert(slot.id.clone(), Json::Object(broken));
            }
            Instances::Event => {
                // events are the string-valued keys directly under the key's table (`anim.menu`; `anim.menu_ms` has an underscore)
                let (table, _) = slot.key().split_once(".{event}").map(|(t, r)| (t.to_string(), r.to_string())).unwrap_or_default();
                let mut per_event = serde_json::Map::new();
                if let Some(o) = lookup(v, &table).as_object() {
                    for (event, val) in o {
                        let Some(id) = val.as_str() else { continue };
                        if event.contains('_') {
                            continue;
                        }
                        let r = resolve(slot, id);
                        put(&mut pkg, &slot.publish_at().replace("pkg.", "").replace("{event}", event), json!(r.url()));
                        per_event.insert(event.clone(), r.json());
                    }
                }
                info.insert(slot.id.clone(), Json::Object(per_event));
            }
            Instances::One | Instances::Monitor => {
                let r = resolve(slot, lookup(v, &slot.key()).as_str().unwrap_or(""));
                pkg.insert(slot.publish_at().replace("pkg.", ""), json!(r.url()));
                info.insert(slot.id.clone(), r.json());
            }
        }
    }
    (Json::Object(pkg), Json::Object(info), Json::Object(parts), Json::Object(widgets))
}

/// Resolve standalone user extensions (`slots.toml` slot `extension`) once globally:
/// returns `(ext_pkgs, broken_map)` where `ext_pkgs.<id>` = `{url, name, version, gpu, enabled, active, disabled, reason}`.
pub fn resolve_extensions(slots: &Slots, v: &Json) -> (Json, Json) {
    let mut ext_pkgs = serde_json::Map::new();
    let mut broken = serde_json::Map::new();
    let Some(slot) = slots.get("extension") else {
        return (Json::Object(ext_pkgs), Json::Object(broken));
    };
    let lang = crate::i18n::current().lang.clone();
    let enabled_exts: Vec<String> = lookup(v, "extensions.enabled")
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let safe_mode = lookup(v, "extensions.safe_mode").as_bool().unwrap_or(false);
    for (id, dir, _) in crate::packages::list(&slot.kind) {
        let r = resolve_in(&[dir.parent().map(Path::to_path_buf).unwrap_or_default()], slot, &id, &lang);
        let m = crate::manifest::Manifest::read(&dir).unwrap_or_default();
        let name = Some(m.name.get(&lang).to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
        let is_enabled = enabled_exts.iter().any(|x| x == &id);
        let dis_reason = crate::disabled::get("extension", &id);
        let forbidden = r.file.as_ref().and_then(|_| {
            crate::manifest::forbidden_qml(&dir).into_iter().next().map(|(f, line, what)| {
                format!("{}:{line} uses forbidden `{what}`", f.file_name().unwrap_or_default().to_string_lossy())
            })
        });
        let runnable = r.file.is_some() && forbidden.is_none();
        let reason = dis_reason.clone().or(forbidden).unwrap_or_else(|| if r.file.is_none() { r.reason.clone() } else { String::new() });
        let active = !safe_mode && is_enabled && runnable && dis_reason.is_none();
        ext_pkgs.insert(
            id.clone(),
            json!({
                "url": if runnable { r.url() } else { String::new() },
                "name": name,
                "version": m.version,
                "gpu": m.gpu,
                "enabled": is_enabled,
                "active": active,
                "disabled": dis_reason.is_some(),
                "reason": reason,
            }),
        );
        if !runnable || dis_reason.is_some() {
            broken.insert(
                id.clone(),
                json!({ "package": id, "file": if runnable { r.url() } else { String::new() }, "fallback_from": id, "reason": reason, "disabled": dis_reason.is_some() }),
            );
        }
    }
    (Json::Object(ext_pkgs), Json::Object(broken))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-slots-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn package(root: &Path, id: &str, manifest: &str, files: &[&str]) {
        let d = root.join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("kvarts.toml"), manifest).unwrap();
        for f in files {
            std::fs::write(d.join(f), "import QtQuick\nItem {}\n").unwrap();
        }
    }

    #[test]
    fn builtin_registry_is_consistent() {
        let s = Slots::parse(BUILTIN).unwrap();
        for id in ["panel", "panel-part", "extension", "launcher", "notifications", "decoration", "animation", "osd", "polkit", "session-menu", "clipboard", "shelf", "boot-splash", "greeter", "color-picker", "file-picker", "looks", "switcher", "lockscreen", "snap", "overview", "recorder", "shortcuts", "weather"] {
            assert!(s.get(id).is_some(), "slot {id}");
        }
        for slot in &s.list {
            // the kind and the slot a package names agree with the manifest module
            assert_eq!(crate::manifest::slot_of_kind(&slot.kind), Some(slot.id.as_str()), "{}", slot.id);
            assert!(crate::packages::SHELL_KINDS.contains(&slot.kind.as_str()), "{}", slot.id);
            if slot.instances != Instances::Many {
                assert!(!slot.default.is_empty(), "{} needs a default", slot.id);
                // the default package ships in packages/<kind>/<default>/<file>
                let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages").join(&slot.kind);
                assert!(root.join(&slot.default).join(&slot.file).is_file(), "{}: default package missing", slot.id);
            }
        }
        assert!(s.get("panel").unwrap().per_monitor());
        assert_eq!(s.get("panel").unwrap().key(), "slot.panel");
        assert_eq!(s.get("animation").unwrap().key(), "anim.{event}");
    }

    /// the default of every chosen slot in slots.toml is the default of its setting
    #[test]
    fn slots_match_the_settings_schema() {
        let reg = crate::Registry::load_from(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        let s = Slots::parse(BUILTIN).unwrap();
        for slot in s.list.iter().filter(|s| matches!(s.instances, Instances::One | Instances::Monitor)) {
            let f = reg.field(&slot.key()).unwrap_or_else(|| panic!("no setting {}", slot.key()));
            assert_eq!(crate::Registry::default_of(f), json!(slot.default), "{}", slot.id);
            assert_eq!(f.per_monitor(), slot.per_monitor(), "{}: scope", slot.id);
        }
    }

    #[test]
    fn choice_runs_or_falls_back_with_a_reason() {
        let base = tmp("resolve");
        let (user, builtin) = (base.join("user"), base.join("builtin"));
        let slot = Slots::parse(BUILTIN).unwrap().get("panel").unwrap().clone();
        let roots = [user.clone(), builtin.clone()];
        package(&builtin, "kvarts", "id = \"kvarts\"\napi = 1\nslot = \"panel\"\n", &["Main.qml"]);
        package(&user, "mine", "id = \"mine\"\napi = 1\nslot = \"panel\"\n", &["Main.qml"]);
        package(&user, "future", "id = \"future\"\napi = 99\nslot = \"panel\"\n", &["Main.qml"]);
        package(&user, "ancient", "id = \"ancient\"\napi = 0\nslot = \"panel\"\n", &["Main.qml"]);
        package(&user, "broken", "id = [", &["Main.qml"]);
        package(&user, "hollow", "id = \"hollow\"\napi = 1\nslot = \"panel\"\n", &[]);
        package(&user, "other", "id = \"other\"\napi = 1\nslot = \"launcher\"\n", &["Main.qml"]);

        let ok = resolve_in(&roots, &slot, "mine", "en");
        assert_eq!((ok.package.as_str(), ok.fallback_from.as_str(), ok.reason.as_str()), ("mine", "", ""));
        assert_eq!(ok.file, Some(user.join("mine/Main.qml")));
        // an empty choice is the default
        assert_eq!(resolve_in(&roots, &slot, "", "en").package, "kvarts");

        for (id, part) in [("future", "newer Kvarts"), ("ancient", "old Kvarts"), ("broken", "broken manifest"), ("hollow", "no Main.qml"), ("other", "not \"panel\""), ("nowhere", "not installed"), ("../x", "bad package id")] {
            let r = resolve_in(&roots, &slot, id, "en");
            assert_eq!(r.package, "kvarts", "{id}");
            assert_eq!(r.file, Some(builtin.join("kvarts/Main.qml")), "{id}");
            assert_eq!(r.fallback_from, id);
            assert!(r.reason.contains(part), "{id}: {}", r.reason);
        }
        let j = resolve_in(&roots, &slot, "future", "en").json();
        assert_eq!(j["package"], "kvarts");
        assert_eq!(j["fallback_from"], "future");
        assert!(j["file"].as_str().unwrap().starts_with("file://"));
    }

    /// a user copy that cannot run does not hide the built-in package of the same id
    #[test]
    fn broken_copy_falls_through_to_the_builtin_of_its_id() {
        let base = tmp("shadow");
        let (user, builtin) = (base.join("user"), base.join("builtin"));
        let slot = Slots::parse(BUILTIN).unwrap().get("panel").unwrap().clone();
        package(&builtin, "kvarts", "id = \"kvarts\"\napi = 1\nslot = \"panel\"\n", &["Main.qml"]);
        package(&user, "kvarts", "id = \"kvarts\"\napi = 99\nslot = \"panel\"\n", &["Main.qml"]);
        let r = resolve_in(&[user, builtin.clone()], &slot, "kvarts", "en");
        assert_eq!(r.file, Some(builtin.join("kvarts/Main.qml")));
        assert_eq!(r.fallback_from, "");
    }

    #[test]
    fn no_default_means_nothing() {
        let base = tmp("nodefault");
        let slot = Slots::parse(BUILTIN).unwrap().get("panel").unwrap().clone();
        let r = resolve_in(&[base.join("none")], &slot, "kvarts", "en");
        assert_eq!((r.package.as_str(), r.file.is_none()), ("", true));
        assert_eq!(r.fallback_from, "kvarts");
    }
}

/// What a panel's editor shows of every part in `parts` (`resolve_all`): `part_cards.<id>` = `{name, desc, icon}`.
pub fn part_cards(parts: &Json) -> Json {
    let lang = crate::i18n::current().lang.clone();
    let mut out = serde_json::Map::new();
    for (id, dir, _) in crate::packages::list("panel-parts") {
        if parts.get(&id).is_none() {
            continue;
        }
        let m = crate::manifest::Manifest::read(&dir).unwrap_or_default();
        let name = Some(m.name.get(&lang).to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
        let desc = m.description.as_ref().map(|d| d.get(&lang).to_string()).unwrap_or_default();
        out.insert(id, json!({ "name": name, "desc": desc, "icon": m.icon.unwrap_or_default() }));
    }
    Json::Object(out)
}
