use anyhow::{Context, Result};
use serde::Deserialize;
use std::{collections::BTreeMap, path::PathBuf};

/// Text shown to people, written in English: `title = "Dock"`. It is translated by the catalogs
/// (see `i18n`). A table of translations (`{ en = "Dock", ru = "Док" }`) is still read, for old packages.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    /// `{ text = "Connect", context = "section" }`: the same English with a different meaning
    /// (a heading, not a button) gets its own translation
    InContext(InContext),
    Map(BTreeMap<String, String>),
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InContext {
    pub text: String,
    pub context: String,
}
impl Text {
    pub fn get(&self, lang: &str) -> String {
        match self {
            Text::Plain(s) if s.is_empty() => String::new(),
            Text::Plain(s) => crate::i18n::catalog(lang).tr(s),
            Text::InContext(c) => crate::i18n::catalog(lang).trc(&c.context, &c.text),
            Text::Map(m) => m.get(lang).or_else(|| m.get("en")).or_else(|| m.values().next()).cloned().unwrap_or_default(),
        }
    }
}
impl Default for Text {
    fn default() -> Self {
        Text::Plain(String::new())
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Group {
    pub id: String,
    #[serde(default)]
    pub title: Text,
    #[serde(default = "d100")]
    pub order: i32,
    /// the picture in the header of the group's pages (a bust: herodotos, antoninus, orator, matron, youth)
    pub hero: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Page {
    pub id: String,
    pub group: String,
    #[serde(default)]
    pub title: Text,
    pub subtitle: Option<Text>,
    /// short mono tag shown at the right of the sidebar entry
    pub tag: Option<String>,
    #[serde(default = "d100")]
    pub order: i32,
    /// the picture in the page header, overriding the group's (see Group::hero)
    pub hero: Option<String>,
    /// its picture in a flat list of pages: a name from shell/qml/Kvarts/Controls/glyphs.js
    pub icon: Option<String>,
    /// the plate behind it: one of `style::TINTS`
    pub tint: Option<String>,
    /// older ids that still open this page (`kvarts-settings proxy`); `id#section` also opens that section
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Toggle,
    Choice,
    Text,
    /// a text that is shown as dots (a password); stored like any value
    Password,
    Number,
    Slider,
    /// `#rrggbb` (empty = inherit from the active theme), with a swatch
    Color,
    /// list of themes to pick from (filled from the themes directory)
    Gallery,
    /// a button; `key` names the action, nothing is stored
    Action,
    /// a list the user adds to, removes from and reorders (value: array of strings, see `item`). The settings window
    /// draws it when the items are picked (`choices` or `source`), and then `max` is the most it holds; typed lists
    /// are drawn only among widget options
    List,
    /// an editable list of `trigger=action` pairs (value: array of strings); `choices` = triggers, `actions` = actions
    Binds,
    /// window-button layout "LEFT|CENTRE|RIGHT" (comma lists), edited by drag and drop
    Buttons,
    /// the ordered list of panel parts (value: comma-separated names), edited by drag and drop;
    /// `choices` = the parts built into the panel, installed applets are offered too
    Parts,
    /// a gallery of installable packages with previews (`source` = the package kind, see `packages.rs`):
    /// pick one, install more from a folder/archive, delete your own
    Packages,
    /// the screen layout (Displays page): drag screens around, per-screen mode/scale/rotation; nothing stored
    Displays,
    /// a read-only line about the system; the settings window knows the value by `key`, nothing is stored
    Info,
    /// global keys of one action (`shortcut` names it); value: array of key names, `[]` = none
    Shortcut,
    /// the user's own shortcuts: array of "KEYS<tab>command"
    Commands,
    /// a switch for each app that has sent a notification (value: array of the ids switched off)
    Apps,
    /// standalone user extensions list with enable/disable switches, status, logs and drill-down settings (value: array of enabled ids)
    Extensions,
    /// a title over a group of widget options; nothing is stored
    Header,
    /// a font family, of the theme or an own one (widget options)
    Font,
    /// an installed application: the id of its desktop file (widget options)
    App,
    /// an icon: a name of the icon theme or a picture's path (widget options)
    Icon,
    /// a value a program keeps and edits by itself (the layout of desktop widgets); no row in Settings
    Data,
}

/// Where a setting may differ: one value for the whole profile, or a value per monitor
/// (`scope = "monitor"` on a field or a whole section; docs/ARCHITECTURE.md §8).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    Global,
    Monitor,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: Text,
}

/// `when = { key = "wallpaper.slideshow", is = true }`: shown only while another setting has this value
/// (or one of a list of values). A list of conditions means all of them.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cond {
    pub key: String,
    pub is: toml::Value,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum When {
    One(Cond),
    All(Vec<Cond>),
}
impl When {
    pub fn conds(&self) -> &[Cond] {
        match self {
            When::One(c) => std::slice::from_ref(c),
            When::All(v) => v,
        }
    }
    /// does every condition hold, given the effective value of a setting (`get`)?
    pub fn holds(&self, get: &dyn Fn(&str) -> Option<serde_json::Value>) -> bool {
        self.conds().iter().all(|c| {
            let Some(v) = get(&c.key) else { return false };
            let is = |w: &toml::Value| serde_json::to_value(w).is_ok_and(|w| w == v);
            match &c.is {
                toml::Value::Array(any) => any.iter().any(is),
                one => is(one),
            }
        })
    }
}

/// `was = { source = "color_mode", role = "wallpaper_role" }`: the keys that used to say where a colour comes from
/// (`theme`, `wallpaper`, else own, kept under the field's own key) and which wallpaper colour
#[derive(Debug, Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Was {
    pub source: String,
    pub role: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Field {
    /// dotted config key, e.g. `dock.margin`
    pub key: String,
    pub kind: Kind,
    #[serde(default)]
    pub title: Text,
    pub desc: Option<Text>,
    pub default: Option<toml::Value>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<String>,
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// second option list of `binds` fields (the right-hand side of each pair)
    #[serde(default)]
    pub actions: Vec<Choice>,
    /// button caption for `action` fields
    pub button: Option<Text>,
    /// choices are produced at runtime by a provider (see `source.rs`): sinks, wifi, bluetooth, outputs, locales, ...
    pub source: Option<String>,
    /// kept by the system, not in config.toml: a property of the picked mouse, see `mice.rs`
    pub live: Option<String>,
    /// kept by the system and changed at once: the time zone, default applications … (see `state.rs`).
    /// Such a field is transient: never in a profile
    pub state: Option<String>,
    /// `shortcut` fields: "component/action" of KGlobalAccel; component `kvarts` = an action of the shell
    pub shortcut: Option<String>,
    /// shell command run when the value changes (configd) or the action is pressed (Settings);
    /// `{value}`, `{onoff}`, `{other.key}` are substituted
    pub apply: Option<String>,
    /// text fields holding a path: a "…" button opens the file chooser (`file` | `image` | `folder` | `archive`)
    pub browse: Option<String>,
    /// list options of a widget: what each entry is (`text` when omitted, `file`, `app`, `zone`); `max` caps them
    pub item: Option<String>,
    /// colour fields: theme colour token used while the field is empty (shown as the swatch)
    pub inherit: Option<String>,
    /// colour options of a widget: may the colour be half transparent (`#rrggbbaa`)
    #[serde(default)]
    pub alpha: bool,
    /// colour options of a widget: ready colours the picker offers instead of the theme's
    #[serde(default)]
    pub palette: Vec<String>,
    /// colour options of a widget: where the user may take the colour from (`theme`, `wallpaper`, `own`). The value
    /// is then `theme:<token>`, `wallpaper:<role>` or `#rrggbb`, and the desktop hands the widget the colour itself
    #[serde(default)]
    pub sources: Vec<String>,
    /// the older options a `sources` field replaces, so that what users have stored keeps its look
    pub was: Option<Was>,
    /// never written to config.toml (passwords, "selected network" pickers)
    #[serde(default)]
    pub transient: bool,
    /// the state of a device (volume, radios): switching to a profile that does not set it leaves it alone
    #[serde(default)]
    pub device: bool,
    /// `monitor` = may differ per monitor; omitted = the section's scope, else global
    pub scope: Option<Scope>,
    pub when: Option<When>,
}

impl Field {
    /// may this setting have its own value on each monitor?
    pub fn per_monitor(&self) -> bool {
        self.scope == Some(Scope::Monitor)
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Section {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: Text,
    /// 0 = left column, 1 = right column, 2 = full width above both; omitted = balanced automatically
    pub column: Option<u8>,
    /// default scope of the section's fields
    pub scope: Option<Scope>,
    /// the section folds by a click on its title; `true` = folded until opened. Omitted = never folds.
    pub collapsed: Option<bool>,
    /// how the fields are laid out: "swatches" (colours as a grid of tiles), "instrument" (sliders as rulers
    /// with a large reading). Omitted or unknown = one row per field.
    pub layout: Option<String>,
    /// a live sample drawn above the fields: "shape" (corners and borders), "fonts" (type specimen)
    pub preview: Option<String>,
    pub when: Option<When>,
    /// keys declared on other pages that are shown here as well, above the section's own fields: a key has one
    /// declaration, however many places people look for it in
    #[serde(default)]
    pub also: Vec<String>,
    #[serde(default)]
    pub field: Vec<Field>,
    /// set for the sections of a package's settings: shown only while that package is the chosen one
    #[serde(skip)]
    pub gate: Option<Gate>,
    /// set for sections owned by a standalone extension (`extensions/<id>/settings.toml`) on the `extensions` page:
    /// rendered inside that extension's drill-down settings view instead of the top-level extensions list
    #[serde(skip)]
    pub owner: Option<String>,
}

/// A package's settings are shown only while the package is in use: the setting `key` (e.g.
/// `slot.panel`) must hold one of `values` (the package and those that use its settings), or, for a package
/// that is one of several (`list`, a panel part), the comma-separated list in `key` must name it.
#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub key: String,
    pub values: Vec<String>,
    pub list: bool,
}

impl Section {
    /// is this section shown, given the effective value of a setting (`get`)?
    pub fn shown(&self, get: &dyn Fn(&str) -> Option<serde_json::Value>) -> bool {
        if self.when.as_ref().is_some_and(|w| !w.holds(get)) {
            return false;
        }
        match &self.gate {
            None => true,
            Some(g) => get(&g.key)
                .map(|v| {
                    if let Some(arr) = v.as_array() {
                        arr.iter().filter_map(|x| x.as_str()).any(|p| g.values.iter().any(|val| val == p))
                    } else if let Some(s) = v.as_str() {
                        if g.list {
                            s.split(',').any(|p| g.values.iter().any(|val| val == p.trim()))
                        } else {
                            g.values.iter().any(|val| val == s)
                        }
                    } else {
                        false
                    }
                })
                .unwrap_or(false),
        }
    }
}

/// The setting that chooses the package of a kind, and the key prefix every setting of such a package
/// must use: `panels/kvarts` → `slot.panel`, `panels.kvarts.`. The key is the slot's (`slots.toml`).
/// A panel part has no choice of its own: its settings show while the Kvarts dock's layout lists it
/// (`panels.kvarts.layout`); the last value tells that.
pub fn package_slot(kind: &str, id: &str) -> Option<(String, String, bool)> {
    let slots = crate::slots::Slots::load();
    let slot = slots.by_kind(kind)?;
    let prefix = format!("{kind}.{id}.");
    match slot.instances {
        crate::slots::Instances::Many if kind == "panel-parts" => Some(("panels.kvarts.layout".into(), prefix, true)),
        crate::slots::Instances::Many if kind == "extensions" => Some(("extensions.enabled".into(), prefix, true)),
        crate::slots::Instances::Many => None,
        crate::slots::Instances::Event => None,
        _ => Some((slot.key(), prefix, false)),
    }
}

/// is `shortcut` an action of the package with key prefix `prefix`: `kvarts/<prefix><name>`?
fn own_action(shortcut: Option<&str>, prefix: &str) -> bool {
    shortcut.and_then(|s| s.strip_prefix("kvarts/")).and_then(|s| s.strip_prefix(prefix)).is_some_and(|n| !n.is_empty() && !n.contains('/'))
}

#[derive(Debug, Deserialize, Default)]
struct Manifest {
    #[serde(default)]
    group: Vec<Group>,
    /// add sections to an existing page without defining it
    extends: Option<String>,
    page: Option<Page>,
    #[serde(default)]
    section: Vec<Section>,
}

#[derive(Debug, Clone)]
pub struct PageDef {
    pub page: Page,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Default)]
pub struct Registry {
    pub groups: Vec<Group>,
    pub pages: Vec<PageDef>,
}

fn d100() -> i32 {
    100
}

/// `$KVARTS_SETTINGS_PATH` (colon separated), else user, local and system `settings.d` dirs.
pub fn search_path() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("KVARTS_SETTINGS_PATH") {
        return std::env::split_paths(&p).collect();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let mut v = vec![data_home.join("kvarts/settings.d"), "/usr/local/share/kvarts/settings.d".into(), "/usr/share/kvarts/settings.d".into()];
    v.insert(0, home.join(".config/kvarts/settings.d"));
    v
}

impl Registry {
    pub fn load() -> Registry {
        Self::load_from(&search_path())
    }

    pub fn load_from(dirs: &[PathBuf]) -> Registry {
        let mut reg = Registry::default();
        let mut extra: Vec<(String, Vec<Section>)> = vec![];
        let mut seen = std::collections::HashSet::new();
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
            files.sort();
            for f in files {
                // an earlier directory shadows a later one with the same file name
                let name = f.file_name().unwrap().to_owned();
                if !seen.insert(name) {
                    continue;
                }
                match Self::parse(&f) {
                    Ok(m) => reg.add(m, &mut extra),
                    Err(e) => eprintln!("kvarts-config: {}: {e:#}", f.display()),
                }
            }
        }
        // every package may bring the settings of its own: they extend a page, shown only while the package is chosen
        for f in crate::packages::settings_manifests() {
            match Self::parse(&f) {
                Ok(m) => {
                    if let Err(e) = Self::add_package(&f, m, &mut extra) {
                        eprintln!("kvarts-config: {}: {e:#}", f.display());
                    }
                }
                Err(e) => eprintln!("kvarts-config: {}: {e:#}", f.display()),
            }
        }
        for (id, secs) in extra {
            // a page merged into another one keeps its id as an alias, and what extends it follows it there
            let id = reg.resolve_page(&id).map(|(p, _)| p).unwrap_or(id);
            match reg.pages.iter_mut().find(|p| p.page.id == id) {
                Some(p) => p.sections.extend(secs),
                None => eprintln!("kvarts-config: sections extend unknown page '{id}'"),
            }
        }
        // what the system keeps is never part of a profile
        for f in reg.pages.iter_mut().flat_map(|p| p.sections.iter_mut()).flat_map(|s| s.field.iter_mut()) {
            f.transient |= f.state.is_some();
        }
        reg.groups.sort_by_key(|g| g.order);
        reg.pages.sort_by_key(|p| p.page.order);
        reg
    }

    fn parse(path: &std::path::Path) -> Result<Manifest> {
        let s = std::fs::read_to_string(path)?;
        toml::from_str(&s).context("invalid manifest")
    }

    /// `settings.toml` of a package: sections for an existing page, gated to the package, whose keys must
    /// all start with the package's own prefix (`panels.kvarts.`), so packages never share settings
    fn add_package(path: &std::path::Path, mut m: Manifest, extra: &mut Vec<(String, Vec<Section>)>) -> Result<()> {
        let dir = path.parent().context("no package folder")?;
        let id = dir.file_name().and_then(|s| s.to_str()).context("package folder")?.to_string();
        let kind = dir.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let (key, prefix, list) = package_slot(&kind, &id).context("this kind of package has no settings yet")?;
        if m.page.is_some() {
            anyhow::bail!("a package's settings extend a page (extends = \"…\"); they do not define one");
        }
        let values: Vec<String> = std::iter::once(id.clone()).chain(crate::packages::sharing_settings(&kind, &id)).collect();
        let is_ext = kind == "extensions";
        let target = match m.extends.take() {
            Some(t) => t,
            None if is_ext => "extensions".to_string(),
            None => anyhow::bail!("a package's settings need extends = \"<page>\""),
        };
        // the animations the slot plays keep their shared keys (`anim.<event>…`), themes set them too
        let events = crate::slots::Slots::load().by_kind(&kind).map(|s| s.animations.clone()).unwrap_or_default();
        let shared = |k: &str| events.iter().any(|e| k.strip_prefix("anim.").is_some_and(|k| k == e || k == format!("{e}_ms") || k == format!("{e}_curve")));
        let prefix_when = |w: &mut When| {
            let fix = |c: &mut Cond| {
                if !c.key.contains('.') {
                    c.key = format!("{prefix}{}", c.key);
                }
            };
            match w {
                When::One(c) => fix(c),
                When::All(v) => v.iter_mut().for_each(fix),
            }
        };
        for s in &mut m.section {
            if is_ext {
                if let Some(w) = &mut s.when {
                    prefix_when(w);
                }
            }
            s.field.retain_mut(|f| {
                // a package never brings shell commands: `apply` exists only in the built-in schemas
                if f.apply.take().is_some() {
                    eprintln!("kvarts-config: {}: \"{}\": `apply` is ignored in package settings", path.display(), f.key);
                }
                if is_ext {
                    if !f.key.contains('.') && !f.key.is_empty() {
                        f.key = format!("{prefix}{}", f.key);
                    }
                    if let Some(w) = &mut f.when {
                        prefix_when(w);
                    }
                    if f.kind == Kind::Shortcut {
                        if let Some(sc) = &mut f.shortcut {
                            if !sc.contains('/') && !sc.is_empty() {
                                *sc = format!("kvarts/{prefix}{sc}");
                            }
                        }
                    }
                }
                let ok = f.key.starts_with(&prefix) || shared(&f.key);
                if !ok {
                    eprintln!("kvarts-config: {}: \"{}\" must start with \"{prefix}\"", path.display(), f.key);
                    return false;
                }
                // a package's key action lives in its own namespace: it cannot take the shell's shortcut
                if f.kind == Kind::Shortcut && !own_action(f.shortcut.as_deref(), &prefix) {
                    eprintln!("kvarts-config: {}: \"{}\": shortcut must be \"kvarts/{prefix}<name>\"", path.display(), f.key);
                    return false;
                }
                true
            });
            if is_ext && target == "extensions" {
                // extension's own settings are always configurable from its drill-down page (even while toggled off);
                // namespace section id so two extensions with the same section id never collide in fold state
                s.id = format!("{id}:{}", s.id);
                s.owner = Some(id.clone());
            } else {
                s.gate = Some(Gate { key: key.clone(), values: values.clone(), list });
            }
        }
        Self::inherit_scope(&mut m.section);
        extra.push((target, m.section));
        Ok(())
    }

    /// a section's scope is the default of its fields
    fn inherit_scope(sections: &mut [Section]) {
        for s in sections {
            for f in &mut s.field {
                if f.scope.is_none() {
                    f.scope = s.scope;
                }
            }
        }
    }

    fn add(&mut self, mut m: Manifest, extra: &mut Vec<(String, Vec<Section>)>) {
        Self::inherit_scope(&mut m.section);
        for g in m.group {
            if !self.groups.iter().any(|x| x.id == g.id) {
                self.groups.push(g);
            }
        }
        match (m.page, m.extends) {
            (Some(page), _) => {
                if !self.pages.iter().any(|p| p.page.id == page.id) {
                    self.pages.push(PageDef { page, sections: m.section });
                }
            }
            (None, Some(id)) => extra.push((id, m.section)),
            (None, None) => {}
        }
    }

    /// the page (and section, when the alias or `#fragment` names one) an id opens: a page's own id or one of its older ids
    pub fn resolve_page(&self, id: &str) -> Option<(String, String)> {
        let (base, frag) = id.split_once('#').unwrap_or((id, ""));
        if let Some(p) = self.pages.iter().find(|p| p.page.id == base) {
            return Some((p.page.id.clone(), frag.to_string()));
        }
        self.pages.iter().find_map(|p| {
            p.page.aliases.iter().find_map(|a| {
                let (old, sec) = a.split_once('#').unwrap_or((a, ""));
                (old == base).then(|| (p.page.id.clone(), if !frag.is_empty() { frag.to_string() } else { sec.to_string() }))
            })
        })
    }

    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.pages.iter().flat_map(|p| p.sections.iter().flat_map(|s| s.field.iter()))
    }

    /// does showing anything depend on the value of `key`?
    pub fn is_condition(&self, key: &str) -> bool {
        let uses = |w: &Option<When>| w.as_ref().is_some_and(|w| w.conds().iter().any(|c| c.key == key));
        self.pages.iter().flat_map(|p| p.sections.iter()).any(|s| uses(&s.when) || s.field.iter().any(|f| uses(&f.when)))
    }

    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields().find(|f| f.key == key)
    }

    /// Default of one field (explicit `default`, else a neutral value for its kind).
    pub fn default_of(f: &Field) -> serde_json::Value {
        use serde_json::json;
        if let Some(d) = &f.default {
            if let Ok(v) = serde_json::to_value(d) {
                return v;
            }
        }
        match f.kind {
            Kind::Toggle => json!(false),
            Kind::Number | Kind::Slider => json!(f.min.unwrap_or(0.0)),
            Kind::Choice => json!(f.choices.first().map(|c| c.value.clone()).unwrap_or_default()),
            Kind::Text | Kind::Password | Kind::Color | Kind::Action | Kind::Parts | Kind::Data | Kind::App | Kind::Icon => json!(""),
            Kind::Gallery => json!("kvarts"),
            Kind::Binds | Kind::Shortcut | Kind::Commands | Kind::Apps | Kind::Extensions | Kind::List => json!([]),
            Kind::Buttons => json!("||"),
            Kind::Packages | Kind::Displays | Kind::Info | Kind::Header => json!(""),
            Kind::Font => json!("theme:ui"),
        }
    }
}

/// what an entry of a widget's list option can be
const ITEMS: [&str; 4] = ["text", "file", "app", "zone"];

/// theme colours and wallpaper colours a sourced colour option can name; the desktop's side is optionSource.js
pub const THEME_COLOURS: [&str; 8] = ["accent", "ink-bright", "ink", "dim", "gold", "red", "paper", "well"];
pub const WALLPAPER_COLOURS: [&str; 4] = ["accent", "dominant", "light", "dark"];
pub const SOURCES: [&str; 3] = ["theme", "wallpaper", "own"];
/// the theme's fonts a font option can name (`theme:ui`); its sources are "theme" and "own"
pub const THEME_FONTS: [&str; 2] = ["ui", "mono"];

fn is_hex(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|d| (d.len() == 6 || d.len() == 8) && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// is `v` a value a font field offering `sources` can hold: `theme:ui`, or an own family
fn font_from(sources: &[String], v: &str) -> bool {
    let has = |s: &str| sources.iter().any(|x| x == s);
    match v.strip_prefix("theme:") {
        Some(t) => has("theme") && THEME_FONTS.contains(&t),
        None => has("own") && !v.is_empty() && !v.starts_with("wallpaper:"),
    }
}

/// is `v` a value a field offering `sources` can hold
fn from_sources(sources: &[String], v: &str) -> bool {
    let has = |s: &str| sources.iter().any(|x| x == s);
    match v.split_once(':') {
        Some(("theme", t)) => has("theme") && THEME_COLOURS.contains(&t),
        Some(("wallpaper", r)) => has("wallpaper") && WALLPAPER_COLOURS.contains(&r),
        _ => has("own") && (v.is_empty() || is_hex(v)),
    }
}

/// Something wrong in one `[[field]]` of an `options.toml`: which one (from 0), the line's key, and why.
#[derive(Debug, Clone)]
pub struct Issue {
    pub field: usize,
    pub attr: &'static str,
    pub why: String,
}

/// `options.toml` of a desktop widget: the settings of one placed widget (each copy has its own values, kept with the
/// widget and saved in presets). Fields only; the keys are plain names (`color`), not dotted config keys.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct WidgetOptions {
    #[serde(default)]
    pub field: Vec<Field>,
}

impl WidgetOptions {
    pub const KINDS: [Kind; 12] = [Kind::List, Kind::App, Kind::Icon, Kind::Font, Kind::Toggle, Kind::Choice, Kind::Text, Kind::Number, Kind::Slider, Kind::Color, Kind::Header, Kind::Action];

    /// Read and check `<dir>/options.toml` (no file = no options). Wrong fields are dropped with a message,
    /// so one mistake does not hide the others.
    pub fn read(dir: &std::path::Path) -> WidgetOptions {
        let path = dir.join("options.toml");
        let Ok(text) = std::fs::read_to_string(&path) else { return WidgetOptions::default() };
        match toml::from_str::<WidgetOptions>(&text) {
            Ok(o) => {
                let (o, issues) = o.checked();
                for i in issues {
                    eprintln!("kvarts-config: {}: {}", path.display(), i.why);
                }
                o
            }
            Err(e) => {
                eprintln!("kvarts-config: {}: {e}", path.display());
                WidgetOptions::default()
            }
        }
    }

    /// Drop what a widget cannot use and say why: the desktop logs it, `kvarts-ctl widget check` shows it.
    pub(crate) fn checked(mut self) -> (WidgetOptions, Vec<Issue>) {
        let mut issues: Vec<Issue> = vec![];
        let mut seen: Vec<String> = vec![];
        let mut index = 0;
        // the place in the file of each field that stays
        let mut at: Vec<usize> = vec![];
        self.field.retain_mut(|f| {
            let n = index;
            index += 1;
            let plain = f.key.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && f.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            let why = if !plain {
                Some("a key is lowercase letters, digits and _")
            } else if seen.contains(&f.key) {
                Some("the key is used twice")
            } else if !Self::KINDS.contains(&f.kind) {
                Some("this kind of field is not available for widgets")
            } else if f.apply.is_some() || f.source.is_some() || f.live.is_some() || f.shortcut.is_some() {
                Some("`apply`, `source`, `live` and `shortcut` are not available for widgets")
            } else {
                None
            };
            if let Some(why) = why {
                issues.push(Issue { field: n, attr: "key", why: format!("\"{}\": {why}", f.key) });
                return false;
            }
            seen.push(f.key.clone());
            at.push(n);
            true
        });
        for (f, &n) in self.field.iter_mut().zip(&at) {
            f.palette.retain(|c| {
                let ok = is_hex(c);
                if !ok {
                    issues.push(Issue { field: n, attr: "palette", why: format!("\"{}\": `palette` takes #rrggbb or #rrggbbaa, not \"{c}\"", f.key) });
                }
                ok
            });
        }
        for f in self.field.iter_mut().filter(|f| f.kind == Kind::Font && f.sources.is_empty()) {
            f.sources = vec!["theme".into(), "own".into()];
        }
        for (f, &n) in self.field.iter_mut().zip(&at) {
            if f.sources.is_empty() {
                continue;
            }
            let key = f.key.clone();
            let mut say = |attr: &'static str, what: String| issues.push(Issue { field: n, attr, why: format!("\"{key}\": {what}") });
            let font = f.kind == Kind::Font;
            if f.kind != Kind::Color && !font {
                say("sources", "`sources` is for colour and font fields".into());
                f.sources.clear();
                continue;
            }
            f.sources.retain(|s| {
                let ok = SOURCES.contains(&s.as_str()) && !(font && s == "wallpaper");
                if !ok {
                    let takes = if font { "\"theme\" and \"own\"" } else { "\"theme\", \"wallpaper\" and \"own\"" };
                    say("sources", format!("`sources` takes {takes}, not \"{s}\""));
                }
                ok
            });
            if font && f.sources.is_empty() {
                f.sources = vec!["theme".into(), "own".into()];
            }
            let Some(first) = f.sources.first() else { continue };
            let fits = if font { font_from } else { from_sources };
            if !f.default.as_ref().and_then(|d| d.as_str()).is_some_and(|d| fits(&f.sources, d)) {
                if f.default.is_some() {
                    say("default", "`default` is not a value of the offered sources".into());
                }
                let d = match first.as_str() {
                    "theme" if font => "theme:ui",
                    "theme" => "theme:accent",
                    "wallpaper" => "wallpaper:accent",
                    _ => "",
                };
                f.default = Some(toml::Value::String(d.into()));
            }
        }
        for (f, &n) in self.field.iter_mut().zip(&at) {
            let key = f.key.clone();
            let mut say = |attr: &'static str, what: &str| issues.push(Issue { field: n, attr, why: format!("\"{key}\": {what}") });
            if f.kind != Kind::List {
                if f.item.take().is_some() {
                    say("item", "`item` is for list fields");
                }
                continue;
            }
            if f.item.as_deref().is_some_and(|i| !ITEMS.contains(&i)) {
                say("item", "`item` takes \"text\", \"file\", \"app\" or \"zone\"");
                f.item = None;
            }
            f.item.get_or_insert_with(|| "text".into());
            if f.default.as_ref().is_some_and(|d| !d.as_array().is_some_and(|a| a.iter().all(|v| v.is_str()))) {
                say("default", "`default` of a list is an array of strings");
                f.default = None;
            }
        }
        for (f, &n) in self.field.iter_mut().zip(&at) {
            let Some(what) = &f.browse else { continue };
            let files = f.kind == Kind::List && f.item.as_deref() == Some("file");
            let why = if f.kind != Kind::Text && !files {
                Some("`browse` is for text fields and lists of files")
            } else if !matches!(what.as_str(), "file" | "image" | "folder") {
                Some("`browse` takes \"file\", \"image\" or \"folder\"")
            } else {
                None
            };
            if let Some(why) = why {
                issues.push(Issue { field: n, attr: "browse", why: format!("\"{}\": {why}", f.key) });
                f.browse = None;
            }
        }
        // a condition may name only another option of the same widget
        let keys: Vec<String> = self.field.iter().map(|f| f.key.clone()).collect();
        for (f, &n) in self.field.iter_mut().zip(&at) {
            if f.when.as_ref().is_some_and(|w| w.conds().iter().any(|c| !keys.contains(&c.key))) {
                issues.push(Issue { field: n, attr: "when", why: format!("\"{}\": `when` names an option that does not exist", f.key) });
                f.when = None;
            }
        }
        (self, issues)
    }

    /// `{ key: default }`
    pub fn defaults(&self) -> serde_json::Value {
        serde_json::Value::Object(self.field.iter().filter(|f| !matches!(f.kind, Kind::Header | Kind::Action)).map(|f| (f.key.clone(), Registry::default_of(f))).collect())
    }

    /// What the desktop needs to draw the form: the fields with their text already translated.
    pub fn json(&self, lang: &str) -> serde_json::Value {
        use serde_json::json;
        let kind = |k: Kind| format!("{k:?}").to_lowercase();
        self.field
            .iter()
            .map(|f| {
                json!({
                    "key": f.key, "kind": kind(f.kind), "title": f.title.get(lang),
                    "desc": f.desc.as_ref().map(|d| d.get(lang)).unwrap_or_default(),
                    "default": Registry::default_of(f), "item": f.item, "min": f.min, "max": f.max, "step": f.step, "unit": f.unit,
                    "button": f.button.as_ref().map(|b| b.get(lang)), "browse": f.browse, "alpha": f.alpha, "palette": f.palette, "sources": f.sources, "was": f.was,
                    "choices": f.choices.iter().map(|c| json!({ "value": c.value, "label": c.label.get(lang) })).collect::<Vec<_>>(),
                    "when": f.when.as_ref().map(|w| w.conds().iter().map(|c| json!({ "key": c.key, "is": c.is })).collect::<Vec<_>>()),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// a panel part's settings.toml is found like any package's and shown while the layout names the part
    #[test]
    fn panel_part_settings_follow_the_layout() {
        let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/panel-parts/note/settings.toml");
        let mut extra = vec![];
        Registry::add_package(&f, Registry::parse(&f).unwrap(), &mut extra).unwrap();
        let (page, sections) = &extra[0];
        assert_eq!(page, "applets");
        let s = &sections[0];
        assert!(s.field.iter().all(|f| f.key.starts_with("panel-parts.note.")));
        let layout = |l: &'static str| move |k: &str| (k == "panels.kvarts.layout").then(|| json!(l));
        assert!(s.shown(&layout("menu,|, note ,clock")));
        assert!(!s.shown(&layout("menu,notes,clock")));
        assert!(!s.shown(&layout("")));
    }

    /// a package may declare only actions named after itself
    #[test]
    fn package_actions_are_namespaced() {
        let p = "panels.kvarts.";
        assert!(own_action(Some("kvarts/panels.kvarts.next"), p));
        assert!(!own_action(Some("kvarts/launcher"), p));
        assert!(!own_action(Some("kvarts/panels.classic.next"), p));
        assert!(!own_action(Some("kwin/panels.kvarts.next"), p));
        assert!(!own_action(Some("kvarts/panels.kvarts."), p));
        assert!(!own_action(None, p));
    }

    /// every `when` in the shipped manifests names a setting that exists
    #[test]
    fn conditions_name_real_settings() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files: Vec<_> = std::fs::read_dir(root.join("settings")).unwrap().flatten().map(|e| e.path()).collect();
        for kind in std::fs::read_dir(root.join("packages")).unwrap().flatten().filter(|e| e.path().is_dir()) {
            files.extend(std::fs::read_dir(kind.path()).unwrap().flatten().map(|e| e.path().join("settings.toml")).filter(|p| p.exists()));
        }
        let sections: Vec<Section> = files.iter().flat_map(|f| Registry::parse(f).unwrap().section).collect();
        let keys: Vec<&str> = sections.iter().flat_map(|s| s.field.iter().map(|f| f.key.as_str())).collect();
        for s in &sections {
            for w in s.field.iter().map(|f| &f.when).chain([&s.when]).flatten() {
                for c in w.conds() {
                    assert!(keys.contains(&c.key.as_str()), "when: no setting {}", c.key);
                }
            }
        }
    }

    #[test]
    fn a_condition_takes_one_value_or_any_of_a_list() {
        let w: Section = toml::from_str(r#"when = [{ key = "a", is = ["x", "y"] }, { key = "b", is = true }]"#).unwrap();
        let get = |a: &'static str, b: bool| move |k: &str| Some(if k == "a" { json!(a) } else { json!(b) });
        assert!(w.shown(&get("y", true)));
        assert!(!w.shown(&get("z", true)));
        assert!(!w.shown(&get("x", false)));
    }

    /// a panel's settings follow `slot.panel`, the choice of the slot
    #[test]
    fn package_settings_follow_the_slot_key() {
        assert_eq!(package_slot("panels", "kvarts"), Some(("slot.panel".into(), "panels.kvarts.".into(), false)));
        assert_eq!(package_slot("decorations", "x").unwrap().0, "slot.decoration");
        assert_eq!(package_slot("panel-parts", "note").unwrap().2, true);
        assert_eq!(package_slot("wallpapers", "x"), None);
    }
    /// no setting of a built-in package is dropped for a wrong name (the daemons only log it)
    #[test]
    fn built_in_packages_lose_no_settings() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let dirs = |p: &std::path::Path| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
        let mut seen = 0;
        for f in dirs(&root).iter().flat_map(|k| dirs(k)).map(|p| p.join("settings.toml")).filter(|f| f.is_file()) {
            let m = Registry::parse(&f).unwrap();
            let want: usize = m.section.iter().map(|s| s.field.len()).sum();
            let mut extra = vec![];
            Registry::add_package(&f, m, &mut extra).unwrap();
            let got: usize = extra.iter().flat_map(|(_, l)| l).map(|s| s.field.len()).sum();
            assert_eq!(got, want, "{}", f.display());
            seen += 1;
        }
        assert!(seen > 5);
    }

    #[test]
    fn widget_lists_are_checked() {
        let o: WidgetOptions = toml::from_str(
            r#"
            [[field]]
            key = "zones"
            kind = "list"
            item = "zone"
            default = ["Asia/Tokyo"]
            [[field]]
            key = "names"
            kind = "list"
            item = "number"
            default = "one"
            [[field]]
            key = "files"
            kind = "list"
            item = "file"
            browse = "image"
            [[field]]
            key = "on"
            kind = "toggle"
            item = "app"
            "#,
        )
        .unwrap();
        let (o, issues) = o.checked();
        assert_eq!(o.defaults(), json!({ "zones": ["Asia/Tokyo"], "names": [], "files": [], "on": false }));
        assert_eq!(o.field[1].item.as_deref(), Some("text"));
        assert_eq!(o.field[2].browse.as_deref(), Some("image"));
        assert_eq!(o.field[3].item, None);
        assert_eq!(issues.iter().map(|i| (i.field, i.attr)).collect::<Vec<_>>(), [(1, "item"), (1, "default"), (3, "item")]);
    }

    #[test]
    fn widget_options_are_checked() {
        let o: WidgetOptions = toml::from_str(
            r#"
            [[field]]
            key = "mode"
            kind = "choice"
            choices = [{ value = "a", label = "A" }, { value = "b", label = "B" }]
            [[field]]
            key = "color"
            kind = "color"
            when = { key = "mode", is = "b" }
            [[field]]
            key = "Bad.key"
            kind = "toggle"
            [[field]]
            key = "mode"
            kind = "toggle"
            [[field]]
            key = "run"
            kind = "action"
            [[field]]
            key = "themes"
            kind = "gallery"
            [[field]]
            key = "x"
            kind = "toggle"
            when = { key = "nope", is = true }
            "#,
        )
        .unwrap();
        let o = o.checked().0;
        let keys: Vec<_> = o.field.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["mode", "color", "run", "x"]);
        assert!(o.field[3].when.is_none());
        assert_eq!(o.defaults(), json!({ "mode": "a", "color": "", "x": false }));
        assert_eq!(o.json("en")[1]["when"][0]["key"], "mode");
        // transparency is off unless the widget says so, and only real colours are offered
        assert_eq!(o.json("en")[1]["alpha"], false);
        let c: WidgetOptions = toml::from_str("[[field]]\nkey = \"c\"\nkind = \"color\"\nalpha = true\npalette = [\"#ff0000\", \"#00000080\", \"red\"]").unwrap();
        let c = c.checked().0.json("en");
        assert_eq!((&c[0]["alpha"], &c[0]["palette"]), (&json!(true), &json!(["#ff0000", "#00000080"])));
        assert!(toml::from_str::<WidgetOptions>("[[section]]").is_err());
    }

    #[test]
    fn colour_sources_are_checked() {
        let o: WidgetOptions = toml::from_str(
            r##"
            [[field]]
            key = "a"
            kind = "color"
            sources = ["theme", "wallpaper", "own"]
            default = "wallpaper:light"
            was = { source = "a_mode", role = "a_role" }
            [[field]]
            key = "b"
            kind = "color"
            sources = ["wallpaper", "sky"]
            default = "theme:accent"
            [[field]]
            key = "c"
            kind = "color"
            sources = ["own"]
            default = "#ff0000"
            [[field]]
            key = "d"
            kind = "toggle"
            sources = ["theme"]
            [[field]]
            key = "e"
            kind = "color"
            "##,
        )
        .unwrap();
        let o = o.checked().0;
        assert_eq!(o.defaults(), json!({ "a": "wallpaper:light", "b": "wallpaper:accent", "c": "#ff0000", "d": false, "e": "" }));
        let j = o.json("en");
        assert_eq!(j[0]["was"], json!({ "source": "a_mode", "role": "a_role" }));
        assert_eq!((&j[1]["sources"], &j[3]["sources"], &j[4]["sources"]), (&json!(["wallpaper"]), &json!([]), &json!([])));
    }

    /// the shipped widgets' options pass the checks unchanged
    #[test]
    fn shipped_widget_colours_have_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/widgets");
        for (id, default) in [("clock", "theme:ink-bright"), ("soundbar", "wallpaper:accent")] {
            let o = WidgetOptions::read(&root.join(id));
            assert_eq!(o.defaults()["color"], default, "{id}");
        }
    }
}
