//! Rices: one folder that changes the whole look. It holds a manifest (`kvarts.toml` with `kind = "rice"`) and, all of it
//! optional, a theme (`theme.toml`), values of settings (`settings.toml`), the look of the parts (`style.toml`), ordinary packages (`packages/<kind>/<id>/`) and
//! pictures (`wallpapers/`). The chosen one is `rice.name`; its values lie under the user's own and above a theme's.
use crate::{manifest::Manifest, slots::Instances, theme::ThemeDef, Slots};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const DEFAULT_RICE: &str = "kvarts";
/// longest chain of `extends`
const MAX_CHAIN: usize = 8;

/// Kinds whose packages run where a mistake costs more than a wrong look: the lock screen, the login and boot screens, the
/// password window. A rice cannot bring them.
pub const NO_CODE_KINDS: [&str; 4] = ["lockscreen", "greeter", "boot-splash", "polkit"];
/// and these it cannot even choose among the installed ones: applying them takes the password
pub(crate) const NO_CHOICE_SLOTS: [&str; 2] = ["greeter", "boot-splash"];

/// Settings of the system itself, by the start of their key. A rice changes the look and nothing else: not the network, the
/// keys, what is hidden from screen sharing or what starts with the session. `LOOK_KEYS` are the exceptions.
pub(crate) const SYSTEM_KEYS: &[&str] = &[
    "about.", "autostart.", "bluetooth.", "capture.", "catalog.", "clipboard.", "defaults.", "display.", "extensions.", "file_picker.", "general.", "keyboard.", "keys.", "locale.",
    "login.", "looks.", "mouse.", "notifications.", "picker.", "polkit.", "power.", "privacy.", "proxy.", "record.", "rice.", "session.", "shelf.", "sound.", "taskbar.",
    "text.", "time.", "updates.", "wifi.", "wm.",
];
pub(crate) const LOOK_KEYS: &[&str] = &["wm.deco_radius", "wm.pin_border", "notifications.time_line", "looks.card_width", "looks.tilt", "looks.dim", "looks.visible"];

/// may a rice give this setting a value?
pub fn may_set(key: &str) -> bool {
    LOOK_KEYS.iter().any(|k| key.starts_with(k)) || !SYSTEM_KEYS.iter().any(|k| key.starts_with(k))
}

/// the part of the manifest only rices have
#[derive(Debug, Clone, Default, Deserialize)]
struct Extra {
    #[serde(default)]
    kind: String,
    extends: Option<String>,
    /// an installed theme, instead of a `theme.toml` here
    theme: Option<String>,
    /// which of `wallpapers/` to show, when there are several
    wallpaper: Option<String>,
    #[serde(default)]
    slots: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct Rice {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub extends: Option<String>,
    /// `theme.toml`, with the id `theme_id(<rice>)`
    pub theme: Option<ThemeDef>,
    /// `theme-light.toml`: its light half, used when `theme.mode` is "light"; what it does not set comes from `theme.toml`
    pub light: Option<ThemeDef>,
    /// default of a setting → value, those of `extends` included (but not those of the rice `kvarts`: they lie lower)
    pub settings: BTreeMap<String, Json>,
    /// `style.toml`: how the parts look, that of `extends` included
    pub style: crate::style::Layer,
    /// (kind, id) of the packages in it
    pub packages: Vec<(String, String)>,
    /// what is wrong with it, for its author: `file: message`. The rest of the rice works.
    pub problems: Vec<String>,
    /// what does nothing in this version of Kvarts but harms nothing either
    pub notes: Vec<String>,
    pub builtin: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Rices {
    pub list: Vec<Rice>,
}

/// the id of the theme inside a rice; no file of `themes/` can take it
pub fn theme_id(rice: &str) -> String {
    format!("rice:{rice}")
}

/// is `package` a name that a package of `rice` may have: its own, or one that starts with it
pub fn owns(rice: &str, package: &str) -> bool {
    package.strip_prefix(rice).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

/// the rice folders under `roots`, the first of every id: (folder, built-in)
pub fn folders(roots: &[(PathBuf, bool)]) -> Vec<(PathBuf, bool)> {
    let mut out: Vec<(PathBuf, bool)> = vec![];
    for (root, builtin) in roots {
        for p in subdirs(root) {
            let id = name_of(&p);
            // `.new` and `.old` are there for a moment while a package is replaced
            let passing = id.ends_with(".new") || id.ends_with(".old");
            // everything falls back to the standard rice, so nothing can stand in for it
            let standard = id == DEFAULT_RICE && !builtin && roots.iter().any(|(r, b)| *b && crate::manifest::is_package(&r.join(&id)));
            if !passing && !standard && crate::manifest::is_package(&p) && !out.iter().any(|(o, _)| name_of(o) == id) {
                out.push((p, *builtin));
            }
        }
    }
    out
}

/// is this folder a rice (its manifest says `kind = "rice"`)?
pub fn is_rice(dir: &Path) -> bool {
    let text = std::fs::read_to_string(dir.join(crate::manifest::FILE)).unwrap_or_default();
    toml::from_str::<Extra>(&text).is_ok_and(|e| e.kind == "rice")
}

/// a package inside a rice that runs its own code or asks for something
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub id: String,
    pub name: String,
    pub permissions: Vec<String>,
}

fn has_code(dir: &Path, depth: usize) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).any(|p| {
        if p.is_dir() { depth > 0 && has_code(&p, depth - 1) } else { p.extension().is_some_and(|x| ["qml", "js", "mjs", "frag", "vert", "qsb"].iter().any(|c| x == *c)) }
    })
}

/// every package of the rice in `dir` that runs its own code or asks for something, for the one question before installing
pub fn asks(dir: &Path) -> Vec<Ask> {
    let lang = crate::i18n::current().lang.clone();
    let mut v = vec![];
    // QML that draws a part is code like any other
    let style = std::fs::read_to_string(dir.join(crate::style::FILE)).map(|t| crate::style::read(&t).values).unwrap_or_default();
    if style.iter().any(|(k, v)| crate::style::kind_of(k) == Some(crate::style::Kind::Code) && v != "") {
        v.push(Ask { id: "parts".into(), name: crate::i18n::tr(crate::i18n::tr_noop("Own drawing of parts")), permissions: vec![] });
    }
    for kind in subdirs(&dir.join("packages")) {
        for p in subdirs(&kind) {
            let Some(m) = Manifest::read(&p) else { continue };
            if !m.permissions.is_empty() || has_code(&p, 4) {
                let name = m.name.get(&lang);
                v.push(Ask { id: format!("{}/{}", name_of(&kind), m.id), name: if name.is_empty() { m.id.clone() } else { name }, permissions: m.permissions });
            }
        }
    }
    v
}

/// what `new` asks for beyond `old`: a package that was not there, or one that wants more
pub fn asks_more(old: &[Ask], new: &[Ask]) -> Vec<Ask> {
    new.iter()
        .filter_map(|n| match old.iter().find(|o| o.id == n.id) {
            None => Some(n.clone()),
            Some(o) => {
                let added: Vec<String> = n.permissions.iter().filter(|p| !o.permissions.contains(p)).cloned().collect();
                (!added.is_empty()).then(|| Ask { permissions: added, ..n.clone() })
            }
        })
        .collect()
}

/// Read a rice that is about to be installed from `dir`, whatever that folder is called. Anything wrong with it is a refusal here,
/// and so is a name that is taken: a rice must not stand in for a package that is there without it.
pub fn incoming(dir: &Path) -> anyhow::Result<Rice> {
    let id = Manifest::read(dir).filter(|m| !m.id_from_folder).map(|m| m.id).unwrap_or_default();
    if !Manifest::valid_id(&id) || id.starts_with('.') || id.contains(':') {
        anyhow::bail!("kvarts.toml: id is missing or cannot be a folder name");
    }
    let r = Rice::read_as(dir, id, &Slots::load()).ok_or_else(|| anyhow::anyhow!("there is no kvarts.toml"))?;
    if !r.problems.is_empty() {
        anyhow::bail!("{}", r.problems.join("; "));
    }
    let taken = |kind: &str, id: &str| crate::i18n::fill(&crate::i18n::tr(crate::i18n::tr_noop("{kind}/{id} is already installed and does not belong to this rice")), &[("kind", &kind), ("id", &id)]);
    if crate::packages::roots("rices").iter().any(|(d, builtin)| *builtin && d.join(&r.id).is_dir()) {
        anyhow::bail!(taken("rices", &r.id));
    }
    for (kind, id) in &r.packages {
        // the previous version of the same rice is what gets replaced
        let own = Path::new(&r.id).join("packages").join(kind).join(id);
        if crate::packages::list(kind).iter().any(|(i, p, _)| i == id && !p.ends_with(&own)) {
            anyhow::bail!(taken(kind, id));
        }
    }
    Ok(r)
}

/// where a version that was replaced is kept
fn previous(id: &str) -> PathBuf {
    crate::packages::user_dir("rices").join(format!("{id}.old"))
}

pub fn has_previous(id: &str) -> bool {
    Manifest::valid_id(id) && previous(id).is_dir()
}

/// change places with the version that was there before; doing it twice changes nothing
pub fn rollback(id: &str) -> anyhow::Result<()> {
    if !has_previous(id) {
        anyhow::bail!("{id}: there is no previous version");
    }
    let old = previous(id);
    let now = old.with_file_name(id);
    let aside = old.with_file_name(format!("{id}.new"));
    if now.is_dir() {
        std::fs::rename(&now, &aside)?;
    }
    if let Err(e) = std::fs::rename(&old, &now) {
        let _ = std::fs::rename(&aside, &now);
        return Err(e.into());
    }
    if aside.is_dir() {
        std::fs::rename(&aside, &old)?;
    }
    Ok(())
}

impl Rice {
    /// Read one folder, without what it `extends`. A manifest that does not parse gives a rice with `problems` and nothing else.
    pub fn read(dir: &Path, slots: &Slots) -> Option<Rice> {
        Self::read_as(dir, name_of(dir), slots)
    }

    /// the same for a folder that will be called `id` once it is installed
    fn read_as(dir: &Path, id: String, slots: &Slots) -> Option<Rice> {
        let manifest = Manifest::read(dir)?;
        let mut r = Rice { id, dir: dir.to_path_buf(), ..Default::default() };
        if let Some(e) = manifest.problem("rices") {
            r.problems.push(e.text(&crate::i18n::current().lang));
            r.manifest = manifest;
            return Some(r);
        }
        let text = std::fs::read_to_string(dir.join(crate::manifest::FILE)).unwrap_or_default();
        let extra: Extra = toml::from_str(&text).unwrap_or_else(|e| {
            r.problems.push(format!("kvarts.toml: {e}"));
            Extra::default()
        });
        if extra.kind != "rice" {
            r.problems.push("kvarts.toml: kind = \"rice\" is missing".into());
        }
        if manifest.id != r.id {
            r.problems.push(format!("kvarts.toml: the id \"{}\" is not the name of the folder, \"{}\"", manifest.id, r.id));
        }
        r.manifest = manifest;
        r.extends = extra.extends;

        r.read_settings();
        r.read_style();
        r.read_packages(slots);
        for (slot, package) in extra.slots {
            match slots.get(&slot) {
                _ if NO_CHOICE_SLOTS.contains(&slot.as_str()) => r.problems.push(format!("kvarts.toml: a rice cannot choose \"{slot}\"")),
                Some(s) if !s.key().contains('{') && s.instances != Instances::Many => {
                    r.settings.insert(s.key(), json!(package));
                }
                _ => r.problems.push(format!("kvarts.toml: there is no slot \"{slot}\" to choose for")),
            }
        }
        r.read_theme(extra.theme);
        r.read_wallpaper(extra.wallpaper);
        Some(r)
    }

    fn read_settings(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.dir.join("settings.toml")) else { return };
        let table: toml::Table = match toml::from_str(&text) {
            Ok(t) => t,
            Err(e) => return self.problems.push(format!("settings.toml: {e}")),
        };
        let mut flat = BTreeMap::new();
        crate::theme::flatten("", &table, &mut flat);
        for (k, v) in flat {
            let k = crate::store::moved_key(&k);
            if NO_CHOICE_SLOTS.iter().any(|s| k == format!("slot.{s}")) || !may_set(&k) {
                self.problems.push(format!("settings.toml: a rice cannot set \"{k}\""));
            } else {
                let v = self.own_picture(&k, v);
                self.settings.insert(k, v);
            }
        }
    }

    /// `wallpapers/<file>` as the value of any setting that takes a picture means the one in this folder
    fn own_picture(&mut self, key: &str, v: Json) -> Json {
        let Some(name) = v.as_str().and_then(|v| v.strip_prefix("wallpapers/")).filter(|_| key != "wallpaper.path") else { return v };
        let file = self.dir.join("wallpapers").join(name);
        if name.contains('/') || !file.is_file() {
            self.problems.push(format!("settings.toml: {key}: there is no \"{name}\" in wallpapers/"));
            return json!("");
        }
        json!(file.to_string_lossy())
    }

    fn read_style(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.dir.join(crate::style::FILE)) else { return };
        let read = crate::style::read(&text);
        self.style = read.values;
        self.own_parts();
        self.problems.extend(read.problems.into_iter().map(|p| format!("style.toml: {p}")));
        self.notes.extend(read.unknown.into_iter().map(|k| format!("style.toml: \"{k}\" is not known here and does nothing")));
    }

    /// The files `style.toml` names are those of this folder, checked here; a bad one leaves the part as it is.
    fn own_parts(&mut self) {
        use crate::style::Kind;
        for (key, value) in std::mem::take(&mut self.style) {
            let kind = crate::style::kind_of(&key);
            let name = value.as_str().filter(|v| !v.is_empty() && matches!(kind, Some(Kind::Picture | Kind::Code)));
            let Some(name) = name else {
                self.style.insert(key, value);
                continue;
            };
            let found = if kind == Some(Kind::Code) {
                crate::parts::inside(&self.dir, name, "qml")
            } else {
                crate::parts::inside(&self.dir, name, "svg").and_then(|f| crate::parts::read_svg(&f).map(|_| f).map_err(|why| format!("{name} {why}")))
            };
            match found {
                Ok(file) => {
                    self.style.insert(key, json!(file.to_string_lossy()));
                }
                Err(why) => self.problems.push(format!("style.toml: \"{key}\": {why}")),
            }
        }
    }

    /// a slot for which there is exactly one package here takes it by itself
    fn read_packages(&mut self, slots: &Slots) {
        for dir in subdirs(&self.dir.join("packages")) {
            let kind = name_of(&dir);
            if NO_CODE_KINDS.contains(&kind.as_str()) {
                self.problems.push(format!("packages/{kind}: a rice cannot bring packages of this kind"));
                continue;
            }
            if !crate::packages::SHELL_KINDS.contains(&kind.as_str()) {
                self.problems.push(format!("packages/{kind}: there are no packages of this kind"));
                continue;
            }
            let mut ids = vec![];
            for p in subdirs(&dir) {
                let id = name_of(&p);
                let at = format!("packages/{kind}/{id}");
                let Some(m) = Manifest::read(&p) else {
                    self.problems.push(format!("{at}: there is no kvarts.toml"));
                    continue;
                };
                if let Some(why) = m.problem(&kind) {
                    self.problems.push(format!("{at}: {}", why.text(&crate::i18n::current().lang)));
                    continue;
                }
                if m.id != id {
                    self.problems.push(format!("{at}: the id \"{}\" is not the name of the folder", m.id));
                }
                if !owns(&self.id, &id) {
                    self.problems.push(format!("{at}: the name must be \"{0}\" or start with \"{0}-\"", self.id));
                }
                if let Some(s) = slots.by_kind(&kind).filter(|s| !s.file.is_empty() && !p.join(&s.file).is_file()) {
                    self.problems.push(format!("{at}: has no {}", s.file));
                    continue;
                }
                self.packages.push((kind.clone(), id.clone()));
                ids.push(id);
            }
            if let (Some(s), [one]) = (slots.by_kind(&kind), ids.as_slice()) {
                if !s.key().contains('{') && s.instances != Instances::Many {
                    self.settings.entry(s.key()).or_insert_with(|| json!(one));
                }
            }
        }
    }

    fn read_theme(&mut self, named: Option<String>) {
        let id = theme_id(&self.id);
        if self.dir.join("theme.toml").is_file() {
            self.theme = self.theme_in("theme.toml", id.clone());
            if self.theme.is_some() {
                self.settings.insert("theme.name".into(), json!(id));
            }
        } else if let Some(id) = named {
            self.settings.insert("theme.name".into(), json!(id));
        }
        if self.dir.join("theme-light.toml").is_file() {
            if self.theme.is_none() {
                return self.problems.push("theme-light.toml: is the light half of theme.toml, which is not there".into());
            }
            self.light = self.theme_in("theme-light.toml", format!("{id}{}", crate::theme::LIGHT));
            if let Some(l) = self.light.as_mut().filter(|l| l.meta.extends.is_none()) {
                l.meta.extends = Some(id);
            }
        }
    }

    fn theme_in(&mut self, name: &str, id: String) -> Option<ThemeDef> {
        match crate::theme::read_file(&self.dir.join(name), Some(id)) {
            Ok(mut t) => {
                // the same limits, whichever file the value is written in
                let bad: Vec<String> = t.settings.keys().filter(|k| !may_set(k)).cloned().collect();
                for k in bad {
                    t.settings.remove(&k);
                    self.problems.push(format!("{name}: a rice cannot set \"{k}\""));
                }
                if t.meta.name.get("en").is_empty() {
                    t.meta.name = self.manifest.name.clone();
                }
                Some(t)
            }
            Err(e) => {
                self.problems.push(format!("{name}: {e}"));
                None
            }
        }
    }

    fn read_wallpaper(&mut self, named: Option<String>) {
        let dir = self.dir.join("wallpapers");
        let mut pictures: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| crate::packages::is_image(p)).collect();
        pictures.sort();
        let written = self.settings.get("wallpaper.path").and_then(|v| v.as_str().map(str::to_owned)).filter(|v| !v.starts_with('/') && !v.is_empty());
        let picture = match named.or(written) {
            // a plain name: a picture inside the rice, or one of those that come with Kvarts
            Some(n) => {
                let name = name_of(Path::new(&n));
                // installed they are a package folder; in the source tree they lie in packages/, beside rices/
                let built_in = crate::packages::roots("wallpapers").into_iter().filter(|r| r.1).map(|r| r.0)
                    .chain([self.dir.join("../../packages/wallpapers")]);
                let Some(p) = std::iter::once(dir).chain(built_in).map(|d| d.join(&name)).find(|p| p.is_file()) else {
                    self.settings.remove("wallpaper.path");
                    return self.problems.push(format!("wallpapers: there is no \"{n}\""));
                };
                p
            }
            None if self.settings.contains_key("wallpaper.path") => return,
            None => match pictures.as_slice() {
                [one] => one.clone(),
                _ => return,
            },
        };
        self.settings.insert("wallpaper.path".into(), json!(picture.to_string_lossy()));
    }

    /// name in a language; the id if it has none
    pub fn name(&self, lang: &str) -> String {
        Some(self.manifest.name.get(lang)).filter(|n| !n.is_empty()).unwrap_or_else(|| self.id.clone())
    }
}

/// Everything a change of which may change the look or the list of settings: the folders of the themes, the rices and the packages,
/// and the files of the first two. (path, time) of those that exist; compare two answers, watch the folders in them.
pub fn stamp() -> Vec<(PathBuf, std::time::SystemTime)> {
    let mut v: Vec<PathBuf> = vec![];
    for d in crate::theme::search_path() {
        v.extend(std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")));
        v.push(d);
    }
    let rices = crate::packages::roots("rices");
    for (d, _) in folders(&rices) {
        v.extend(["kvarts.toml", "theme.toml", "theme-light.toml", "settings.toml", "style.toml", "wallpapers"].iter().map(|f| d.join(f)));
        v.extend(subdirs(&d.join("packages")));
        // the pictures of the parts are drawn anew when one is edited
        v.extend(std::fs::read_dir(d.join("parts")).into_iter().flatten().flatten().map(|e| e.path()));
        v.push(d.join("parts"));
        v.push(d);
    }
    v.extend(rices.into_iter().map(|(d, _)| d));
    v.extend(crate::packages::SHELL_KINDS.iter().flat_map(|k| crate::packages::roots(k)).map(|(d, _)| d));
    v.sort();
    v.dedup();
    v.into_iter().filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (p, t))).collect()
}

impl Rices {
    pub fn load() -> Rices {
        Self::load_from(&crate::packages::roots("rices"), &Slots::load())
    }

    pub fn load_from(roots: &[(PathBuf, bool)], slots: &Slots) -> Rices {
        let own: Vec<Rice> = folders(roots)
            .into_iter()
            .filter_map(|(dir, builtin)| Rice::read(&dir, slots).map(|r| Rice { builtin, ..r }))
            .inspect(|r| r.problems.iter().chain(&r.notes).for_each(|p| eprintln!("kvarts-config: rice {}: {p}", r.id)))
            .collect();
        Rices { list: own.iter().map(|r| inherit(r, &own)).collect() }
    }

    pub fn get(&self, id: &str) -> Option<&Rice> {
        self.list.iter().find(|r| r.id == id)
    }

    /// the rice in use: the chosen one, or `kvarts` when nothing is chosen or it is not installed
    pub fn chosen(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> Option<&Rice> {
        let id = lookup("rice.name");
        id.as_ref().and_then(Json::as_str).and_then(|id| self.get(id)).or_else(|| self.get(DEFAULT_RICE))
    }
}

/// `r` with the settings it does not set itself taken from the rices it `extends`; `kvarts` is under all of them anyway
fn inherit(r: &Rice, all: &[Rice]) -> Rice {
    let mut out = r.clone();
    let mut seen = vec![r.id.clone()];
    let mut next = r.extends.clone();
    while let Some(id) = next.filter(|id| id != DEFAULT_RICE) {
        if seen.contains(&id) || seen.len() > MAX_CHAIN {
            out.problems.push(format!("kvarts.toml: \"extends\" goes round in a loop at {id}"));
            break;
        }
        let Some(p) = all.iter().find(|x| x.id == id) else {
            out.problems.push(format!("kvarts.toml: extends \"{id}\", which is not installed"));
            break;
        };
        for (k, v) in &p.settings {
            out.settings.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let mut style = p.style.clone();
        crate::style::over(&mut style, &out.style);
        out.style = style;
        seen.push(id);
        next = p.extends.clone();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let d = std::env::temp_dir().join(format!("kvarts-rice-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Tmp(d)
        }
        fn file(&self, path: &str, text: &str) -> &Tmp {
            let p = self.0.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
            self
        }
        fn load(&self) -> Rices {
            Rices::load_from(&[(self.0.clone(), false)], &Slots::builtin())
        }
    }
    const HEAD: &str = "api = 1\nkind = \"rice\"\n";

    #[test]
    fn only_the_manifest_is_needed_and_a_single_package_is_chosen_by_itself() {
        let t = Tmp::new("one");
        t.file("bare/kvarts.toml", HEAD);
        t.file("glass/kvarts.toml", &format!("{HEAD}[slots]\nnotifications = \"compact\""))
            .file("glass/packages/panels/glass/kvarts.toml", "slot = \"panel\"")
            .file("glass/packages/panels/glass/Main.qml", "")
            .file("glass/packages/widgets/glass-clock/kvarts.toml", "slot = \"widget\"")
            .file("glass/packages/widgets/glass-clock/Main.qml", "")
            .file("glass/wallpapers/sea.jpg", "");
        let r = t.load();
        assert!(r.get("bare").unwrap().settings.is_empty() && r.get("bare").unwrap().problems.is_empty());
        let g = r.get("glass").unwrap();
        assert_eq!(g.problems, Vec::<String>::new());
        assert_eq!(g.settings["slot.panel"], "glass");
        assert_eq!(g.settings["slot.notifications"], "compact");
        assert!(g.settings["wallpaper.path"].as_str().unwrap().ends_with("glass/wallpapers/sea.jpg"));
        assert!(!g.settings.keys().any(|k| k.contains("widget")), "a widget does not come to the desktop by itself");
    }

    #[test]
    fn a_setting_may_name_a_picture_of_the_rice_and_nothing_outside_of_it() {
        let t = Tmp::new("own-picture");
        t.file("r/kvarts.toml", HEAD).file("r/wallpapers/sea.jpg", "")
            .file("r/settings.toml", "[lockscreen.kvarts]\npicture = \"wallpapers/sea.jpg\"\nfield = \"wallpapers/../kvarts.toml\"\n");
        let all = t.load();
        let r = all.get("r").unwrap();
        assert!(r.settings["lockscreen.kvarts.picture"].as_str().unwrap().ends_with("r/wallpapers/sea.jpg"));
        assert_eq!((r.settings["lockscreen.kvarts.field"].as_str(), r.problems.len()), (Some(""), 1));
    }

    #[test]
    fn two_packages_for_one_slot_wait_for_a_choice() {
        let t = Tmp::new("two");
        t.file("r/kvarts.toml", HEAD);
        for id in ["r", "r-slim"] {
            t.file(&format!("r/packages/panels/{id}/kvarts.toml"), "").file(&format!("r/packages/panels/{id}/Main.qml"), "");
        }
        assert!(!t.load().get("r").unwrap().settings.contains_key("slot.panel"));
    }

    #[test]
    fn a_rice_changes_the_look_and_nothing_else() {
        let t = Tmp::new("limits");
        t.file("r/kvarts.toml", &format!("{HEAD}[slots]\ngreeter = \"x\"\nnothing = \"x\""))
            .file("r/settings.toml", "[look]\nicons = \"Papirus\"\n[proxy]\nmode = \"manual\"\n[keys]\ncustom = []\n[slot]\ngreeter = \"r\"\n[wm]\ndeco_radius = 14\nsnap_gap = 3")
            .file("r/packages/polkit/r/kvarts.toml", "")
            .file("r/packages/panels/other/kvarts.toml", "")
            .file("r/packages/panels/other/Main.qml", "");
        let r = t.load();
        let r = r.get("r").unwrap();
        assert_eq!(r.settings.keys().collect::<Vec<_>>(), ["look.icons", "slot.panel", "wm.deco_radius"]);
        for part in ["proxy.mode", "keys.custom", "slot.greeter", "wm.snap_gap", "cannot choose \"greeter\"", "no slot \"nothing\"", "packages/polkit", "must be \"r\""] {
            assert!(r.problems.iter().any(|p| p.contains(part)), "{part}: {:?}", r.problems);
        }
    }

    #[test]
    fn a_broken_file_leaves_the_rest_working() {
        let t = Tmp::new("broken");
        t.file("a/kvarts.toml", "= nonsense").file("b/kvarts.toml", HEAD).file("b/settings.toml", "look = [").file("b/theme.toml", "[colors]\naccent = \"#123456\"");
        let r = t.load();
        assert_eq!(r.get("a").unwrap().problems.len(), 1);
        let b = r.get("b").unwrap();
        assert!(b.problems.iter().any(|p| p.starts_with("settings.toml:") && p.contains("line 1")), "{:?}", b.problems);
        assert_eq!(b.settings["theme.name"], "rice:b");
        assert_eq!(b.theme.as_ref().unwrap().colors["accent"], "#123456");
    }

    #[test]
    fn extends_fills_the_gaps_and_a_loop_ends() {
        let t = Tmp::new("extends");
        t.file("a/kvarts.toml", &format!("{HEAD}extends = \"b\"")).file("a/settings.toml", "[look]\nicons = \"a\"");
        t.file("b/kvarts.toml", &format!("{HEAD}extends = \"a\"")).file("b/settings.toml", "[look]\nicons = \"b\"\ncursor = \"b\"");
        t.file("c/kvarts.toml", &format!("{HEAD}extends = \"gone\""));
        let r = t.load();
        let a = r.get("a").unwrap();
        assert_eq!((&a.settings["look.icons"], &a.settings["look.cursor"]), (&json!("a"), &json!("b")));
        assert!(a.problems.iter().any(|p| p.contains("loop")));
        assert!(r.get("c").unwrap().problems[0].contains("gone"));
    }

    #[test]
    fn names_that_belong_to_a_rice() {
        assert!(owns("glass", "glass") && owns("glass", "glass-clock"));
        assert!(!owns("glass", "glassy") && !owns("glass", "kvarts") && !owns("glass", "my-glass"));
    }

    /// a new group of settings has to be put on one side or the other
    #[test]
    fn every_group_of_settings_is_known_to_be_look_or_system() {
        const LOOK: [&str; 7] = ["anim", "desktop", "look", "slot", "theme", "wallpaper", "weather"];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings");
        for f in crate::Registry::load_from(&[root]).fields() {
            let group = f.key.split('.').next().unwrap();
            let system = SYSTEM_KEYS.contains(&format!("{group}.").as_str());
            assert!(system != LOOK.contains(&group), "{}: is it the look (LOOK) or the system (SYSTEM_KEYS)?", f.key);
        }
    }

    #[test]
    fn a_rice_comes_in_whole_or_not_at_all() {
        let t = Tmp::new("incoming");
        t.file("clone/kvarts.toml", &format!("id = \"glass\"\n{HEAD}"))
            .file("clone/packages/panels/glass/kvarts.toml", "slot = \"panel\"\npermissions = [\"media\"]")
            .file("clone/packages/panels/glass/Main.qml", "")
            .file("clone/wallpapers/sea.jpg", "");
        let dir = t.0.join("clone");
        assert_eq!(incoming(&dir).unwrap().id, "glass");
        let first = asks(&dir);
        assert_eq!(first, [Ask { id: "panels/glass".into(), name: "glass".into(), permissions: vec!["media".into()] }]);

        t.file("clone/packages/panels/glass/kvarts.toml", "slot = \"panel\"\npermissions = [\"media\", \"exec\"]")
            .file("clone/packages/launchers/glass/kvarts.toml", "slot = \"launcher\"")
            .file("clone/packages/launchers/glass/Main.qml", "");
        let more = asks_more(&first, &asks(&dir));
        assert_eq!(more.iter().map(|a| (a.id.as_str(), a.permissions.len())).collect::<Vec<_>>(), [("launchers/glass", 0), ("panels/glass", 1)]);

        t.file("clone/packages/osd/other/kvarts.toml", "slot = \"osd\"").file("clone/packages/osd/other/Main.qml", "");
        assert!(incoming(&dir).unwrap_err().to_string().contains("packages/osd/other"), "a name of somebody else");
        t.file("nameless/kvarts.toml", HEAD);
        assert!(incoming(&t.0.join("nameless")).is_err());
    }

    #[test]
    fn pictures_and_code_of_parts_stay_in_the_rice_and_code_is_asked_about() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><rect width=\"8\" height=\"8\" fill=\"currentColor\"/></svg>";
        let t = Tmp::new("parts");
        t.file("art/kvarts.toml", HEAD)
            .file("art/parts/button.svg", svg)
            .file("art/parts/bad.svg", "<svg width=\"8\" height=\"8\">\n<script/></svg>")
            .file("art/parts/Slider.qml", "")
            .file("outside.svg", svg)
            .file("art/style.toml", "[part.button]\npicture = \"parts/button.svg\"\nslice = 2\n[part.field]\npicture = \"parts/bad.svg\"\n[part.tile]\npicture = \"../outside.svg\"\n[part.slider]\ncode = \"parts/Slider.qml\"\n[part.toggle]\ncode = \"parts/Toggle.qml\"");
        let r = t.load();
        let r = r.get("art").unwrap();
        assert_eq!(r.style["part.button.picture"], t.0.join("art/parts/button.svg").to_string_lossy().as_ref());
        assert_eq!(r.style["part.slider.code"], t.0.join("art/parts/Slider.qml").to_string_lossy().as_ref());
        assert!(!r.style.contains_key("part.field.picture") && !r.style.contains_key("part.tile.picture") && !r.style.contains_key("part.toggle.code"));
        assert_eq!(r.problems.len(), 3, "{:?}", r.problems);
        assert!(r.problems.iter().any(|p| p.contains("parts/bad.svg") && p.contains("line 2: <script>")), "{:?}", r.problems);
        assert_eq!(asks(&t.0.join("art")).iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["parts"]);

        // drawn for the shell: in the colours of the theme, one file for each look; a user's setting names no file
        let cache = t.0.join("cache");
        let own = |k: &str| (k == "style.part.tag.picture" || k == "style.part.slider.code").then(|| json!("/etc/x.qml"));
        let theme = crate::theme::standard();
        let mut style = crate::Style::new(&[&r.style], &own, &theme);
        assert!(style.text("part.slider.code").ends_with("art/parts/Slider.qml") && style.text("part.tag.picture").is_empty());
        assert!(!style.to_line().contains('/'));
        assert_eq!(style.draw_pictures(&theme, &cache), Vec::<String>::new());
        let drawn = |k: &str| std::fs::read_to_string(style.text(k)).unwrap();
        assert!(style.text("part.button.picture").starts_with(cache.to_str().unwrap()));
        assert_ne!(drawn("part.button.picture"), drawn("part.button.on.picture"));
        assert!(!drawn("part.button.picture").contains("currentColor"));
        // gone since it was read: the standard part
        std::fs::remove_file(t.0.join("art/parts/button.svg")).unwrap();
        let mut style = crate::Style::new(&[&r.style], &|_| None, &theme);
        assert!(!style.draw_pictures(&theme, &cache).is_empty());
        assert_eq!(style.text("part.button.picture"), "");
    }

    fn repo() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
    }

    #[test]
    fn the_standard_rice_names_every_place_and_a_new_user_gets_its_values() {
        let slots = Slots::builtin();
        let r = Rices::load_from(&[(repo().join("rices"), true)], &slots);
        let k = r.get(DEFAULT_RICE).unwrap();
        for s in slots.list.iter().filter(|s| !s.key().contains('{') && s.instances != Instances::Many) {
            if NO_CHOICE_SLOTS.contains(&s.id.as_str()) {
                continue;
            }
            assert_eq!(k.settings.get(&s.key()), Some(&json!(s.default)), "{}", s.id);
        }
        let mut t = crate::Themes::load_from(&[repo().join("themes")]);
        t.rices = r;
        let nobody = |_: &str| None;
        for (key, v) in [("look.icons", "breeze-dark"), ("look.qt_style", "KvartsUI"), ("look.color_scheme", "kvarts"), ("anim.menu", "cascade"), ("slot.panel", "kvarts")] {
            assert_eq!(t.default_of(&nobody, key), Some(json!(v)), "{key}");
        }
    }

    #[test]
    fn nothing_stands_in_for_the_standard_rice() {
        let (mine, theirs) = (Tmp::new("mine"), Tmp::new("theirs"));
        mine.file("kvarts/kvarts.toml", HEAD).file("sea/kvarts.toml", HEAD);
        theirs.file("kvarts/kvarts.toml", HEAD).file("sea/kvarts.toml", HEAD);
        let f = folders(&[(mine.0.clone(), false), (theirs.0.clone(), true)]);
        assert_eq!(f, [(mine.0.join("sea"), false), (theirs.0.join("kvarts"), true)]);
    }
}
