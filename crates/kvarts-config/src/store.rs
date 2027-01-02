//! The user's settings, in layers (docs/ARCHITECTURE.md §8):
//!
//! ```text
//! schema defaults → global theme ([settings.*]) → profile → monitor
//! ```
//!
//! On disk (`$KVARTS_CONFIG_DIR`, else `~/.config/kvarts`):
//!
//! ```text
//! profile                              name of the active profile (missing = "default")
//! profiles/<name>/config.toml          what the user changed in that profile
//! profiles/<name>/monitors/<id>.toml   per-monitor values of `scope = "monitor"` settings
//! ```
//!
//! Only what the user changed is stored; defaults never are. An old `config.toml` next to
//! `profiles/` is moved into `profiles/default/` on first load.
use crate::{schema::Registry, slots::Slots, theme::Themes};
use anyhow::{bail, Result};
use serde_json::Value as Json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const DEFAULT_PROFILE: &str = "default";

/// `$KVARTS_CONFIG_DIR`, else `$XDG_CONFIG_HOME/kvarts`
pub fn config_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("KVARTS_CONFIG_DIR") {
        return p.into();
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("kvarts")
}

/// is this usable as a profile name (it is a folder name)?
pub fn valid_profile(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && !name.starts_with('.') && name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c))
}

/// every profile in `dir`, sorted; "default" is always there
pub fn profiles(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join("profiles"))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().to_str().map(str::to_owned)).filter(|n| valid_profile(n)).collect())
        .unwrap_or_default();
    if !v.iter().any(|p| p == DEFAULT_PROFILE) {
        v.push(DEFAULT_PROFILE.into());
    }
    v.sort();
    v
}

/// the active profile of `dir`
pub fn active_profile(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("profile")).map(|s| s.trim().to_string()).ok().filter(|p| valid_profile(p)).unwrap_or_else(|| DEFAULT_PROFILE.into())
}

/// make `name` the active profile (creating it empty, or as a copy of `copy_from`, if it does not exist)
pub fn switch_profile(dir: &Path, name: &str, copy_from: Option<&str>) -> Result<()> {
    if !valid_profile(name) {
        bail!("bad profile name \"{name}\"");
    }
    let target = dir.join("profiles").join(name);
    if !target.exists() {
        match copy_from.filter(|f| valid_profile(f)).map(|f| dir.join("profiles").join(f)).filter(|f| f.is_dir()) {
            Some(src) => copy_tree(&src, &target)?,
            None => std::fs::create_dir_all(&target)?,
        }
    }
    write_atomic(&dir.join("profile"), &format!("{name}\n"))
}

/// delete a profile that is not active; "default" stays
pub fn delete_profile(dir: &Path, name: &str) -> Result<()> {
    if !valid_profile(name) || name == DEFAULT_PROFILE {
        bail!("profile \"{name}\" cannot be deleted");
    }
    if active_profile(dir) == name {
        bail!("profile \"{name}\" is active");
    }
    let p = dir.join("profiles").join(name);
    if p.is_dir() {
        std::fs::remove_dir_all(p)?;
    }
    Ok(())
}

fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let to = dest.join(e.file_name());
        if e.path().is_dir() { copy_tree(&e.path(), &to)? } else { std::fs::copy(e.path(), to).map(|_| ())? }
    }
    Ok(())
}

pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("tmp.{}.{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    // 0600: the profile may hold a proxy password
    let res = (|| -> Result<()> {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return res;
    }
    if let Some(d) = path.parent() {
        if let Ok(d) = std::fs::File::open(d) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

/// A file that does not parse is moved aside (`config.toml.bad`, never over an earlier one), so the next
/// save does not overwrite what the person wrote by hand.
fn read_table(path: &Path) -> toml::Table {
    let parsed = match std::fs::read_to_string(path) {
        Ok(text) => text.parse::<toml::Table>().map_err(|e| e.to_string()),
        // written by hand in another encoding: as broken as a syntax error
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(e.to_string()),
        Err(_) => return toml::Table::new(),
    };
    match parsed {
        Ok(t) => t,
        Err(e) => {
            let mut bad = path.with_extension("toml.bad");
            if bad.exists() {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                bad = path.with_extension(format!("toml.bad.{t}"));
            }
            eprintln!("kvarts-config: {}: {e}; moved to {}", path.display(), bad.display());
            let _ = std::fs::rename(path, &bad);
            toml::Table::new()
        }
    }
}

/// an old single `config.toml` becomes the "default" profile
fn migrate(dir: &Path) {
    let old = dir.join("config.toml");
    let new = dir.join("profiles").join(DEFAULT_PROFILE).join("config.toml");
    if old.is_file() && !new.exists() {
        if let Err(e) = std::fs::create_dir_all(new.parent().unwrap()).and_then(|_| std::fs::rename(&old, &new)) {
            eprintln!("kvarts-config: moving {} to {}: {e}", old.display(), new.display());
        }
    }
}

/// Layout 2: pinned apps, the taskbar's order and the options of widgets belong to a profile. Every profile gets
/// a copy of what was shared before, once; the old files stay, so an older Kvarts loses nothing.
/// `data` = `$XDG_DATA_HOME`. The `layout` file says it is done; after a failure it is tried again.
pub fn migrate_layout(dir: &Path, data: &Path) {
    let done = dir.join("layout");
    if done.exists() {
        return;
    }
    migrate(dir);
    let run = || -> Result<()> {
        for name in profiles(dir) {
            let pdir = dir.join("profiles").join(&name);
            std::fs::create_dir_all(&pdir)?;
            for f in ["pinned-apps", "task-order"] {
                if dir.join(f).is_file() && !pdir.join(f).exists() {
                    std::fs::copy(dir.join(f), pdir.join(f))?;
                }
            }
            for uid in widget_uids(&pdir) {
                let to = pdir.join("widgets").join(format!("{uid}.json"));
                if to.exists() {
                    continue;
                }
                let kept = std::fs::read_to_string(data.join("kvarts/widget-data").join(format!("{uid}.json"))).ok();
                let options = kept.and_then(|t| serde_json::from_str::<Json>(&t).ok()).and_then(|v| v.get("__options").cloned());
                if let Some(o) = options.filter(Json::is_object) {
                    write_atomic(&to, &o.to_string())?;
                }
            }
        }
        write_atomic(&done, "2\n")
    };
    if let Err(e) = run() {
        eprintln!("kvarts-config: moving settings into the profiles: {e:#}");
    }
}

/// the widgets a profile has on any monitor (their ids are file names, so only plain ones count)
fn widget_uids(pdir: &Path) -> std::collections::BTreeSet<String> {
    let mut files = vec![pdir.join("config.toml")];
    if let Ok(rd) = std::fs::read_dir(pdir.join("monitors")) {
        files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")));
    }
    let mut out = std::collections::BTreeSet::new();
    for f in files {
        let list = t_get(&read_table(&f), "desktop.widgets").and_then(|v| v.as_str().and_then(|s| serde_json::from_str::<Vec<Json>>(s).ok()));
        for uid in list.iter().flatten().filter_map(|e| e.get("uid").and_then(Json::as_str)) {
            if !uid.is_empty() && uid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                out.insert(uid.to_string());
            }
        }
    }
    out
}

// ---- dotted keys in nested tables -----------------------------------------------------------------

fn t_get(t: &toml::Table, key: &str) -> Option<Json> {
    let parts: Vec<&str> = key.split('.').collect();
    let mut t = t;
    for p in &parts[..parts.len() - 1] {
        t = t.get(*p)?.as_table()?;
    }
    serde_json::to_value(t.get(*parts.last()?)?).ok()
}

fn t_set(t: &mut toml::Table, key: &str, value: &Json) {
    let Ok(v) = toml::Value::try_from(value) else { return };
    let parts: Vec<&str> = key.split('.').collect();
    let mut t = t;
    for p in &parts[..parts.len() - 1] {
        let e = t.entry(p.to_string()).or_insert_with(|| toml::Value::Table(Default::default()));
        if !e.is_table() {
            *e = toml::Value::Table(Default::default());
        }
        t = e.as_table_mut().unwrap();
    }
    t.insert(parts.last().unwrap().to_string(), v);
}

/// Settings that moved into their package (`panels/kvarts` …): old key → new key. A key ending in `.`
/// moves everything under it. Applied when a profile is read, so existing values carry over.
pub const MOVED: &[(&str, &str)] = &[
    ("dock.", "panels.kvarts."),
    ("panels.kvarts.volume_percent", "panel-parts.volume.percent"),
    ("panels.kvarts.show_player", "panel-parts.player.show"),
    ("panels.kvarts.player_width", "panel-parts.player.width"),
    ("notifications.position", "notifications.kvarts.position"),
    ("notifications.width", "notifications.kvarts.width"),
    ("launcher.", "launchers.kvarts."),
    // the package of a slot is chosen by `slot.<slot>` (slots.toml)
    ("shell.panel", "slot.panel"),
    ("shell.notifications", "slot.notifications"),
    ("shell.launcher", "slot.launcher"),
    ("wm.deco_style", "slot.decoration"),
];

/// `keyboard.layout1` and `layout2` became the list `keyboard.layouts`; what was chosen carries over
fn join_layouts(table: &mut toml::Table) {
    let Some(kb) = table.get_mut("keyboard").and_then(toml::Value::as_table_mut) else { return };
    let (first, second) = (kb.remove("layout1"), kb.remove("layout2"));
    if (first.is_none() && second.is_none()) || kb.contains_key("layouts") {
        return;
    }
    // the one that was never chosen was the old default
    let name = |v: Option<toml::Value>, default: &str| v.as_ref().and_then(|v| v.as_str()).unwrap_or(default).to_string();
    let mut list = vec![name(first, "us"), name(second, "ru")];
    list.dedup();
    list.retain(|l| !l.is_empty());
    kb.insert("layouts".into(), list.into());
}

/// the current name of a setting key that has moved (`shell.panel` → `slot.panel`), else the key itself;
/// a global theme written for an older Kvarts still sets what it meant
pub fn moved_key(key: &str) -> String {
    // renames can chain (dock.volume_percent -> panels.kvarts.volume_percent -> panel-parts.volume.percent), like the profile loader
    let mut cur = key.to_string();
    for _ in 0..8 {
        let next = MOVED.iter().find_map(|(old, new)| {
            let rest = if old.ends_with('.') { cur.strip_prefix(old) } else { (cur == *old).then_some("") }?;
            Some(format!("{new}{rest}"))
        });
        match next {
            Some(n) if n != cur => cur = n,
            _ => break,
        }
    }
    cur
}

fn leaves(t: &toml::Table, path: &str, out: &mut Vec<(String, Json)>) {
    for (k, v) in t {
        let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
        match v {
            toml::Value::Table(sub) => leaves(sub, &p, out),
            _ => {
                if let Ok(j) = serde_json::to_value(v) {
                    out.push((p, j));
                }
            }
        }
    }
}

/// move the values of `MOVED` (a value already at the new key wins)
fn move_keys(t: &mut toml::Table) {
    for (old, new) in MOVED {
        let mut found = vec![];
        leaves(t, "", &mut found);
        for (k, v) in found {
            let Some(rest) = (if old.ends_with('.') { k.strip_prefix(old) } else { (k == *old).then_some("") }) else { continue };
            let nk = format!("{new}{rest}");
            if t_get(t, &nk).is_none() {
                t_set(t, &nk, &v);
            }
            t_remove(t, &k);
        }
    }
}

fn t_remove(t: &mut toml::Table, key: &str) {
    fn rec(t: &mut toml::Table, parts: &[&str]) {
        if parts.len() == 1 {
            t.remove(parts[0]);
        } else if let Some(sub) = t.get_mut(parts[0]).and_then(|v| v.as_table_mut()) {
            rec(sub, &parts[1..]);
            if sub.is_empty() {
                t.remove(parts[0]);
            }
        }
    }
    let parts: Vec<&str> = key.split('.').collect();
    rec(t, &parts);
}

#[derive(Debug, Clone)]
pub struct Store {
    /// the config folder (`config_dir()`)
    pub dir: PathBuf,
    /// active profile
    pub profile: String,
    /// `profiles/<profile>/config.toml`
    pub path: PathBuf,
    /// only what the user changed; defaults are not written
    table: toml::Table,
    /// monitor id → its values (only `scope = "monitor"` keys count); an emptied one is deleted on save
    monitors: BTreeMap<String, toml::Table>,
    /// what the running session shows; None for a store of a plain folder (tests, the cards of other profiles)
    session: Option<Session>,
}

/// what the wallpaper's colours need beside the settings (`Store::look`)
#[derive(Debug, Clone, Default, PartialEq)]
struct Session {
    monitors: Vec<crate::monitors::Monitor>,
    /// connector → the picture its slideshow shows now, written by the shell
    shown: BTreeMap<String, String>,
}

impl Session {
    fn read() -> Session {
        let rd = std::fs::read_dir(crate::palette::shown_dir()).into_iter().flatten().flatten();
        let shown = rd.filter_map(|e| Some((e.file_name().to_str()?.to_string(), std::fs::read_to_string(e.path()).ok()?.trim().to_string()))).collect();
        Session { monitors: crate::monitors::connected(), shown }
    }
}

/// name of a monitor's own value of `key`, for `Store::look` and unsaved edits
pub fn monitor_key(monitor: &str, key: &str) -> String {
    format!("@{monitor}/{key}")
}

pub fn split_monitor_key(k: &str) -> Option<(&str, &str)> {
    k.strip_prefix('@')?.split_once('/')
}

impl Store {
    pub fn load() -> Store {
        Store { session: Some(Session::read()), ..Self::load_in(&config_dir()) }
    }

    /// the same folder read again
    pub fn reload(&self) -> Store {
        Store { session: self.session.is_some().then(Session::read), ..Self::load_in(&self.dir) }
    }

    /// the monitors changed: the wallpaper that gives the theme its colours may be another one
    pub fn set_connected(&mut self, monitors: &[crate::monitors::Monitor]) {
        if let Some(s) = &mut self.session {
            s.monitors = monitors.to_vec();
        }
    }

    /// `get`, and what a theme needs to find the wallpaper: `@monitors` = `[[connector, id], …]`, `@<id>/<key>` = a monitor's
    /// own value, `@<id>/wallpaper.shown` = the picture of its slideshow
    pub fn look(&self, key: &str) -> Option<Json> {
        if key == "@monitors" {
            let s = self.session.as_ref()?;
            return Some(s.monitors.iter().map(|m| serde_json::json!([m.connector, m.id])).collect());
        }
        let Some((id, key)) = split_monitor_key(key) else { return self.get(key) };
        if key == "wallpaper.shown" {
            let s = self.session.as_ref()?;
            let m = s.monitors.iter().find(|m| m.id == id)?;
            return s.shown.get(&m.connector).map(|p| Json::String(p.clone()));
        }
        t_get(self.monitors.get(id)?, key)
    }

    pub fn load_in(dir: &Path) -> Store {
        migrate(dir);
        Self::load_profile(dir, &active_profile(dir))
    }

    /// the values of one profile, active or not
    pub(crate) fn load_profile(dir: &Path, profile: &str) -> Store {
        let profile = profile.to_string();
        let pdir = dir.join("profiles").join(&profile);
        let mut monitors = BTreeMap::new();
        if let Ok(rd) = std::fs::read_dir(pdir.join("monitors")) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "toml") {
                    if let Some(id) = p.file_stem().and_then(|s| s.to_str()) {
                        monitors.insert(id.to_string(), read_table(&p));
                    }
                }
            }
        }
        let path = pdir.join("config.toml");
        let mut table = read_table(&path);
        move_keys(&mut table);
        join_layouts(&mut table);
        for m in monitors.values_mut() {
            move_keys(m);
        }
        Store { dir: dir.to_path_buf(), table, path, profile, monitors, session: None }
    }

    /// latest change of anything this store reads (profile switch, profile file, monitor files)
    pub fn mtime(&self) -> Option<SystemTime> {
        let mon = self.path.with_file_name("monitors");
        let mut files = vec![self.dir.join("profile"), self.path.clone(), mon.clone()];
        if let Ok(rd) = std::fs::read_dir(&mon) {
            files.extend(rd.flatten().map(|e| e.path()));
        }
        if self.session.is_some() {
            files.extend(std::fs::read_dir(crate::palette::shown_dir()).into_iter().flatten().flatten().map(|e| e.path()));
        }
        files.iter().filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max()
    }

    /// the profile's own value
    pub fn get(&self, key: &str) -> Option<Json> {
        t_get(&self.table, key)
    }

    /// stored value, else the schema default
    pub fn get_or_default(&self, reg: &Registry, key: &str) -> Option<Json> {
        self.get(key).or_else(|| reg.field(key).map(Registry::default_of))
    }

    /// stored value, else what the rice and the theme say, else the schema default
    pub fn effective(&self, reg: &Registry, themes: &crate::Themes, key: &str) -> Option<Json> {
        self.get(key).or_else(|| themes.default_of(&|k| self.get(k), key)).or_else(|| reg.field(key).map(Registry::default_of))
    }

    /// the value on one monitor: its own (for `scope = "monitor"` keys), else `effective`
    pub fn effective_on(&self, reg: &Registry, themes: &crate::Themes, monitor: &str, key: &str) -> Option<Json> {
        self.get_monitor(reg, monitor, key).or_else(|| self.effective(reg, themes, key))
    }

    /// a monitor's own value of a `scope = "monitor"` key
    pub fn get_monitor(&self, reg: &Registry, monitor: &str, key: &str) -> Option<Json> {
        if !reg.field(key).is_some_and(|f| f.per_monitor()) {
            return None;
        }
        t_get(self.monitors.get(monitor)?, key)
    }

    /// every monitor's own value of a `scope = "monitor"` key (monitor id, value), by id
    pub fn monitor_overrides(&self, reg: &Registry, key: &str) -> Vec<(String, Json)> {
        self.monitor_ids().into_iter().filter_map(|m| self.get_monitor(reg, &m, key).map(|v| (m, v))).collect()
    }

    /// ids of monitors that have values of their own
    pub fn monitor_ids(&self) -> Vec<String> {
        self.monitors.iter().filter(|(_, t)| !t.is_empty()).map(|(k, _)| k.clone()).collect()
    }

    pub fn get_f64(&self, key: &str, fallback: f64) -> f64 {
        self.get(key).and_then(|v| v.as_f64()).unwrap_or(fallback)
    }
    pub fn get_bool(&self, key: &str, fallback: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(fallback)
    }
    pub fn get_str(&self, key: &str, fallback: &str) -> String {
        self.get(key).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| fallback.to_owned())
    }

    /// everything stored, on the profile (`key`) and on single monitors (`@<id>/key`)
    pub fn stored(&self) -> BTreeMap<String, Json> {
        let mut out = BTreeMap::new();
        crate::theme::flatten("", &self.table, &mut out);
        for (id, t) in &self.monitors {
            let mut own = BTreeMap::new();
            crate::theme::flatten("", t, &mut own);
            out.extend(own.into_iter().map(|(k, v)| (monitor_key(id, &k), v)));
        }
        out
    }

    pub fn set(&mut self, key: &str, value: &Json) {
        t_set(&mut self.table, key, value);
    }

    /// forget a stored value, so the theme / schema default applies again
    pub fn remove(&mut self, key: &str) {
        t_remove(&mut self.table, key);
    }

    /// give one monitor its own value; refused for keys that are not `scope = "monitor"`
    pub fn set_monitor(&mut self, reg: &Registry, monitor: &str, key: &str, value: &Json) -> Result<()> {
        if !reg.field(key).is_some_and(|f| f.per_monitor()) {
            bail!("{key} is the same on every monitor");
        }
        if monitor.is_empty() || monitor.contains('/') || monitor.starts_with('.') {
            bail!("bad monitor id \"{monitor}\"");
        }
        t_set(self.monitors.entry(monitor.to_string()).or_default(), key, value);
        Ok(())
    }

    /// the monitor follows the profile's value again
    pub fn remove_monitor(&mut self, monitor: &str, key: &str) {
        if let Some(t) = self.monitors.get_mut(monitor) {
            t_remove(t, key);
        }
    }

    /// the stored values are the same, on every monitor too
    pub fn same_values(&self, other: &Store) -> bool {
        self.path == other.path && self.table == other.table && self.monitors == other.monitors
    }

    /// atomic writes (temp file + rename) of the profile and its monitors
    pub fn save(&self) -> Result<()> {
        write_atomic(&self.path, &toml::to_string_pretty(&self.table)?)?;
        let mdir = self.path.with_file_name("monitors");
        for (id, t) in &self.monitors {
            let f = mdir.join(format!("{id}.toml"));
            if t.is_empty() {
                let _ = std::fs::remove_file(&f);
            } else {
                write_atomic(&f, &toml::to_string_pretty(t)?)?;
            }
        }
        Ok(())
    }

    /// What configd publishes: `merged_json` + the resolved theme under `theme`, package files under
    /// `pkg` (file URLs of the chosen packages), `slots` (what each slot resolved to, see `slots`), `parts` (installed
    /// panel parts), the profiles under `profile` / `profiles`, and under `screens.<connector>` what differs on
    /// each monitor (`monitor` = its id, `values` = its own values + its `pkg`).
    pub fn effective_json(&self, reg: &Registry, themes: &Themes, monitors: &[crate::monitors::Monitor]) -> Json {
        let mut v = self.merged_json_with(reg, Some(themes));
        let slots = Slots::load();
        let (pkg, mut slot_info, parts, widgets) = crate::slots::resolve_all(&slots, &v);
        let (ext_pkgs, ext_broken) = crate::slots::resolve_extensions(&slots, &v);
        if let Some(o) = slot_info.as_object_mut() {
            o.insert("extension".into(), ext_broken);
        }
        // connectors: the connected monitors, plus monitors known only by connector that have values
        let mut screens = serde_json::Map::new();
        let mut conns: Vec<(String, String)> = monitors.iter().map(|m| (m.connector.clone(), m.id.clone())).collect();
        for id in self.monitor_ids() {
            if let Some(c) = id.strip_prefix("conn-") {
                if !conns.iter().any(|(k, _)| k == c) {
                    conns.push((c.to_string(), id.clone()));
                }
            }
        }
        for (conn, id) in conns {
            let own = self.monitor_json(reg, &id);
            let mut merged = v.clone();
            overlay(&mut merged, own.clone());
            let mut values = own;
            if let Some(o) = values.as_object_mut() {
                let (p, info) = crate::slots::resolve_monitor(&slots, &merged);
                o.insert("pkg".into(), p);
                o.insert("slots".into(), info);
            }
            screens.insert(conn, serde_json::json!({ "monitor": id, "values": values }));
        }
        if let Some(o) = v.as_object_mut() {
            let theme = themes.resolve(self);
            o.insert("style".into(), themes.style_for_shell(&|k| self.look(k), &theme).to_json());
            o.insert("theme".into(), theme.to_json());
            o.insert("pkg".into(), pkg);
            o.insert("slots".into(), slot_info);
            o.insert("shell".into(), serde_json::json!({ "slots": slots.host_table() }));
            o.insert("part_cards".into(), crate::slots::part_cards(&parts));
            o.insert("parts".into(), parts);
            o.insert("widgets".into(), widgets);
            o.insert("ext_pkgs".into(), ext_pkgs);
            o.insert("profile".into(), Json::String(self.profile.clone()));
            o.insert("profiles".into(), serde_json::json!(profiles(&self.dir)));
            o.insert("screens".into(), Json::Object(screens));
            o.insert("profile_cards".into(), self.profile_cards(reg, themes, monitors));
        }
        v
    }

    /// what the look switcher shows of every profile
    fn profile_cards(&self, reg: &Registry, themes: &Themes, monitors: &[crate::monitors::Monitor]) -> Json {
        let lang = crate::i18n::current().lang.clone();
        let text = |v: Option<Json>| v.and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        profiles(&self.dir)
            .iter()
            .map(|name| {
                let other;
                let st = if *name == self.profile {
                    self
                } else {
                    other = Self::load_profile(&self.dir, name);
                    &other
                };
                let look = themes.resolve(st);
                // connector -> picture, for the monitors that have their own
                let screens: serde_json::Map<String, Json> = monitors
                    .iter()
                    .filter_map(|m| st.get_monitor(reg, &m.id, "wallpaper.path").map(|v| (m.connector.clone(), v)))
                    .collect();
                serde_json::json!({
                    "name": name,
                    "theme": themes.get(&look.id).meta.name.get(&lang),
                    "wallpaper": text(st.effective(reg, themes, "wallpaper.path")),
                    "picture": text(st.effective(reg, themes, "looks.picture")),
                    "screens": screens,
                    "colors": { "paper": look.color("paper"), "ink": look.color("ink"), "accent": look.color("accent") },
                })
            })
            .collect()
    }

    /// a monitor's own values (only `scope = "monitor"` keys), nested
    fn monitor_json(&self, reg: &Registry, id: &str) -> Json {
        let mut root = Json::Object(Default::default());
        for f in reg.fields().filter(|f| f.per_monitor()) {
            if let Some(val) = self.monitors.get(id).and_then(|t| t_get(t, &f.key)) {
                put(&mut root, &f.key, val);
            }
        }
        root
    }

    /// everything, as nested JSON: schema defaults overlaid with stored values (what shells consume)
    pub fn merged_json(&self, reg: &Registry) -> Json {
        self.merged_json_with(reg, None)
    }

    pub fn merged_json_with(&self, reg: &Registry, themes: Option<&crate::Themes>) -> Json {
        let mut root = Json::Object(Default::default());
        for f in reg.fields() {
            put(&mut root, &f.key, Registry::default_of(f));
        }
        if let Some(t) = themes {
            for (k, v) in t.defaults(&|k| self.get(k)) {
                put(&mut root, &k, v);
            }
        }
        if let Ok(stored) = serde_json::to_value(&self.table) {
            overlay(&mut root, stored);
        }
        root
    }
}

fn put(root: &mut Json, key: &str, v: Json) {
    let mut cur = root;
    let parts: Vec<&str> = key.split('.').collect();
    for p in &parts[..parts.len() - 1] {
        cur = cur.as_object_mut().unwrap().entry(p.to_string()).or_insert_with(|| Json::Object(Default::default()));
    }
    cur.as_object_mut().unwrap().insert(parts.last().unwrap().to_string(), v);
}

fn overlay(base: &mut Json, over: Json) {
    match (base, over) {
        (Json::Object(b), Json::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(slot) => overlay(slot, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (slot, v) => *slot = v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitors::Monitor;
    use serde_json::json;

    #[test]
    fn broken_file_is_kept_aside() {
        let d = std::env::temp_dir().join(format!("kvarts-store-bad-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("config.toml");
        std::fs::write(&f, "a = [").unwrap();
        assert!(read_table(&f).is_empty());
        assert_eq!(std::fs::read_to_string(d.join("config.toml.bad")).unwrap(), "a = [");
        write_atomic(&f, "a = 1\n").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("config.toml.bad")).unwrap(), "a = [");
        // not text at all: kept aside too, never overwritten with an empty one
        std::fs::write(&f, b"a = \"\xff\"").unwrap();
        assert!(read_table(&f).is_empty());
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("config.toml.bad")).map(|e| std::fs::read(e.path()).unwrap()).collect();
        assert!(kept.contains(&b"a = \"\xff\"".to_vec()));
        assert!(kept.contains(&b"a = [".to_vec()), "the first one is not lost to the second");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn registry(base: &Path) -> Registry {
        let s = base.join("settings");
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(
            s.join("10-dock.toml"),
            r#"
[page]
id = "dock"
group = "desktop"
[[section]]
id = "place"
scope = "monitor"
  [[section.field]]
  key = "bar.size"
  kind = "number"
  default = 40
  [[section.field]]
  key = "dock.menu_kill"
  kind = "toggle"
  scope = "global"
[[section]]
id = "other"
  [[section.field]]
  key = "general.clock"
  kind = "toggle"
"#,
        )
        .unwrap();
        Registry::load_from(&[s])
    }

    fn repo_themes() -> Themes {
        Themes::load_from(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes")])
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_of_a_package_move_into_it() {
        let d = tmp("moved");
        std::fs::write(
            d.join("config.toml"),
            "[dock]\nthickness = 52\n[notifications]\nposition = \"top-left\"\ntimeout = 9\n[launcher]\nwidth = 600\n",
        )
        .unwrap();
        let st = Store::load_in(&d);
        assert_eq!(st.get("panels.kvarts.thickness"), Some(json!(52)));
        assert_eq!(st.get("dock.thickness"), None);
        assert_eq!(st.get("notifications.kvarts.position"), Some(json!("top-left")));
        assert_eq!(st.get("notifications.position"), None);
        assert_eq!(st.get("notifications.timeout"), Some(json!(9)), "the daemon's own setting stays");
        assert_eq!(st.get("launchers.kvarts.width"), Some(json!(600)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_config_becomes_default_profile() {
        let d = tmp("migrate");
        std::fs::write(d.join("config.toml"), "[bar]\nsize = 52\n").unwrap();
        let st = Store::load_in(&d);
        assert_eq!(st.profile, "default");
        assert_eq!(st.get("bar.size"), Some(json!(52)));
        assert!(!d.join("config.toml").exists());
        assert!(d.join("profiles/default/config.toml").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scopes_from_sections() {
        let d = tmp("scope");
        let reg = registry(&d);
        assert!(reg.field("bar.size").unwrap().per_monitor());
        assert!(!reg.field("dock.menu_kill").unwrap().per_monitor());
        assert!(!reg.field("general.clock").unwrap().per_monitor());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn monitor_layer() {
        let d = tmp("monitor");
        let reg = registry(&d);
        let themes = repo_themes();
        let mut st = Store::load_in(&d);
        st.set("bar.size", &json!(44));
        st.set_monitor(&reg, "ACI-VG27AQ-1", "bar.size", &json!(60)).unwrap();
        // global settings cannot differ per monitor
        assert!(st.set_monitor(&reg, "ACI-VG27AQ-1", "general.clock", &json!(true)).is_err());
        assert!(st.set_monitor(&reg, "../x", "bar.size", &json!(1)).is_err());
        st.save().unwrap();

        let st = Store::load_in(&d);
        assert_eq!(st.effective_on(&reg, &themes, "ACI-VG27AQ-1", "bar.size"), Some(json!(60)));
        assert_eq!(st.effective_on(&reg, &themes, "other", "bar.size"), Some(json!(44)));
        let mons = vec![
            Monitor { connector: "DP-1".into(), id: "ACI-VG27AQ-1".into(), title: "ACI VG27AQ".into() },
            Monitor { connector: "DP-2".into(), id: "DEL-U2720Q-7".into(), title: "DEL U2720Q".into() },
        ];
        let v = st.effective_json(&reg, &themes, &mons);
        assert_eq!(v["bar"]["size"], json!(44));
        assert_eq!(v["screens"]["DP-1"]["monitor"], json!("ACI-VG27AQ-1"));
        assert_eq!(v["screens"]["DP-1"]["values"]["bar"]["size"], json!(60));
        assert!(v["screens"]["DP-2"]["values"]["bar"].is_null());
        assert!(v["screens"]["DP-2"]["values"]["pkg"].is_object());
        assert_eq!(v["profile"], json!("default"));

        // back to the profile's value: the emptied monitor file goes away
        let mut st = Store::load_in(&d);
        st.remove_monitor("ACI-VG27AQ-1", "bar.size");
        st.save().unwrap();
        assert!(!d.join("profiles/default/monitors/ACI-VG27AQ-1.toml").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn connector_only_monitors_are_published() {
        let d = tmp("conn");
        let reg = registry(&d);
        let mut st = Store::load_in(&d);
        st.set_monitor(&reg, "conn-Virtual-1", "bar.size", &json!(30)).unwrap();
        let v = st.effective_json(&reg, &repo_themes(), &[]);
        assert_eq!(v["screens"]["Virtual-1"]["values"]["bar"]["size"], json!(30));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn profiles_switch_copy_delete() {
        let d = tmp("profiles");
        let mut st = Store::load_in(&d);
        st.set("bar.size", &json!(50));
        st.save().unwrap();
        switch_profile(&d, "Games", Some("default")).unwrap();
        let games = Store::load_in(&d);
        assert_eq!((games.profile.as_str(), games.get("bar.size")), ("Games", Some(json!(50))));
        switch_profile(&d, "Work", None).unwrap();
        assert_eq!(Store::load_in(&d).get("bar.size"), None);
        assert_eq!(profiles(&d), vec!["Games", "Work", "default"]);
        assert!(delete_profile(&d, "Work").is_err(), "active");
        assert!(delete_profile(&d, "default").is_err());
        switch_profile(&d, "default", None).unwrap();
        delete_profile(&d, "Work").unwrap();
        assert_eq!(profiles(&d), vec!["Games", "default"]);
        assert!(switch_profile(&d, "../evil", None).is_err());
        // a broken pointer falls back to "default"
        std::fs::write(d.join("profile"), "../evil\n").unwrap();
        assert_eq!(active_profile(&d), "default");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_was_shared_is_copied_into_every_profile_once() {
        let d = tmp("layout");
        let data = d.join("data");
        std::fs::create_dir_all(data.join("kvarts/widget-data")).unwrap();
        std::fs::write(data.join("kvarts/widget-data/clock-1.json"), r#"{"__options":{"color":"red"},"note":"x"}"#).unwrap();
        for p in ["default", "Work"] {
            std::fs::create_dir_all(d.join("profiles").join(p)).unwrap();
        }
        std::fs::write(d.join("profiles/Work/config.toml"), "[desktop]\nwidgets = '[{\"uid\":\"clock-1\"},{\"uid\":\"../evil\"}]'\n").unwrap();
        std::fs::write(d.join("pinned-apps"), "kate\n").unwrap();
        migrate_layout(&d, &data);
        assert_eq!(std::fs::read_to_string(d.join("profiles/default/pinned-apps")).unwrap(), "kate\n");
        assert_eq!(std::fs::read_to_string(d.join("profiles/Work/widgets/clock-1.json")).unwrap(), r#"{"color":"red"}"#);
        assert!(!d.join("profiles/default/widgets").exists());
        assert!(d.join("pinned-apps").is_file(), "the old file stays");
        // done: a later change of the old file is not carried over
        std::fs::write(d.join("pinned-apps"), "gimp\n").unwrap();
        std::fs::remove_file(d.join("profiles/Work/pinned-apps")).unwrap();
        migrate_layout(&d, &data);
        assert!(!d.join("profiles/Work/pinned-apps").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_profile_has_a_card() {
        let d = tmp("cards");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let reg = Registry::load_from(&[root.join("settings")]);
        let themes = crate::Themes::load_from(&[root.join("themes")]);
        let mut st = Store::load_in(&d);
        st.set("wallpaper.path", &json!("/a.jpg"));
        st.save().unwrap();
        switch_profile(&d, "Work", None).unwrap();
        let v = Store::load_in(&d).effective_json(&reg, &themes, &[]);
        let cards = v["profile_cards"].as_array().unwrap();
        assert_eq!(cards.iter().map(|c| c["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Work", "default"]);
        assert_eq!(cards[1]["wallpaper"], "/a.jpg", "of a profile that is not active");
        assert!(cards[1]["colors"]["accent"].as_str().unwrap().starts_with('#'));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// the keys that chose a package before `slots.toml` carry over to `slot.<slot>`
    #[test]
    fn old_package_keys_move_to_slot_keys() {
        let dir = std::env::temp_dir().join(format!("kvarts-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("profiles/default");
        std::fs::create_dir_all(p.join("monitors")).unwrap();
        std::fs::write(p.join("config.toml"), "[shell]\npanel = \"classic\"\nnotifications = \"compact\"\n[wm]\ndeco_style = \"macos\"\nresize_grab = 8\n[slot]\nlauncher = \"mine\"\n[shell2]\nx = 1\n").unwrap();
        std::fs::write(p.join("monitors/conn-DP-1.toml"), "[shell]\npanel = \"topbar\"\n").unwrap();
        let st = Store::load_in(&dir);
        assert_eq!(st.get("slot.panel"), Some(json!("classic")));
        assert_eq!(st.get("slot.notifications"), Some(json!("compact")));
        assert_eq!(st.get("slot.decoration"), Some(json!("macos")));
        assert_eq!(st.get("wm.resize_grab"), Some(json!(8)));
        assert_eq!(st.get("shell.panel"), None);
        assert_eq!(st.get("wm.deco_style"), None);
        assert_eq!(st.monitors["conn-DP-1"]["slot"]["panel"].as_str(), Some("topbar"));
        assert_eq!(moved_key("shell.launcher"), "slot.launcher");
        assert_eq!(moved_key("dock.size"), "panels.kvarts.size");
        assert_eq!(moved_key("look.icons"), "look.icons");
        let joined = |toml: &str| {
            let mut t: toml::Table = toml.parse().unwrap();
            super::join_layouts(&mut t);
            t_get(&t, "keyboard.layouts")
        };
        assert_eq!(joined("[keyboard]\nlayout2 = 'de'"), Some(serde_json::json!(["us", "de"])));
        assert_eq!(joined("[keyboard]\nlayout1 = 'ru'"), Some(serde_json::json!(["ru"])));
        assert_eq!(joined("[keyboard]\nlayout1 = 'fr'\nlayouts = ['es']"), Some(serde_json::json!(["es"])));
        assert_eq!(joined("[keyboard]\ndelay = 600"), None);
    }
}
