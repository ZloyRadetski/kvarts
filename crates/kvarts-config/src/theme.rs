//! Themes: everything visible is a theme (colours, fonts, shape). A theme is a TOML file in
//! `themes/` next to the settings manifests; the user's overrides live in config.toml under
//! `theme.colors.*`, `theme.fonts.*`, `theme.shape.*`, the chosen theme in `theme.name`.
use crate::{schema::Text, store::Store};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::{collections::BTreeMap, path::PathBuf};

pub const DEFAULT_THEME: &str = "kvarts";

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Meta {
    pub id: Option<String>,
    #[serde(default)]
    pub name: Text,
    pub description: Option<Text>,
    pub author: Option<String>,
    /// "dark" | "light" (informational; apps may use it to pick icon/colour-scheme variants)
    pub variant: Option<String>,
    /// id of a theme this one builds on: everything it does not set comes from there
    pub extends: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub(crate) struct File {
    #[serde(default)]
    theme: Meta,
    #[serde(default)]
    colors: BTreeMap<String, String>,
    #[serde(default)]
    fonts: BTreeMap<String, String>,
    #[serde(default)]
    shape: BTreeMap<String, f64>,
    /// a theme is a *global* theme: it may set the default of any setting (window frame, icons,
    /// cursors, sounds, taskbar...). Nested tables or dotted keys: `[settings.wm] deco_style = "macos"`.
    #[serde(default)]
    settings: toml::Table,
}

/// `{a = {b = 1}}` -> `{"a.b": 1}`
pub(crate) fn flatten(prefix: &str, t: &toml::Table, out: &mut BTreeMap<String, Json>) {
    for (k, v) in t {
        let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        match v {
            toml::Value::Table(sub) => flatten(&key, sub, out),
            other => {
                if let Ok(j) = serde_json::to_value(other) {
                    out.insert(key, j);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ThemeDef {
    pub id: String,
    pub meta: Meta,
    pub colors: BTreeMap<String, String>,
    pub fonts: BTreeMap<String, String>,
    pub shape: BTreeMap<String, f64>,
    /// defaults this theme gives to ordinary settings (flattened dotted keys)
    pub settings: BTreeMap<String, Json>,
    pub builtin: bool,
}

/// The theme the whole desktop is drawn with right now.
#[derive(Debug, Clone, Default)]
pub struct Resolved {
    pub id: String,
    pub colors: BTreeMap<String, String>,
    pub fonts: BTreeMap<String, String>,
    pub shape: BTreeMap<String, f64>,
    /// this is a light theme
    pub light: bool,
    /// the theme has a dark and a light half, `theme.mode` picks one
    pub both: bool,
}
impl Resolved {
    pub fn to_json(&self) -> Json {
        json!({ "name": self.id, "colors": self.colors, "fonts": self.fonts, "shape": self.shape, "light": self.light, "both": self.both })
    }
    pub fn color(&self, k: &str) -> &str {
        self.colors.get(k).map(String::as_str).unwrap_or("#ff00ff")
    }
}

/// colours a theme need not name: text on the accent, a quiet plate under what is chosen and the text on it. Each is then
/// the same as another of its colours.
const LIKE: [(&str, &str); 3] = [("accent-ink", "paper"), ("accent-soft", "raised"), ("accent-soft-ink", "ink-bright")];

fn alike(colors: &mut BTreeMap<String, String>) {
    for (k, like) in LIKE {
        let v = colors[like].clone();
        colors.entry(k.into()).or_insert(v);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Themes {
    pub list: Vec<ThemeDef>,
    /// the rices, whose values lie above and (the rice `kvarts`) below a theme's
    pub rices: crate::Rices,
    /// where [`Themes::style_for_shell`] keeps the coloured pictures of the parts; the daemon that feeds the shell says it
    pub pictures: Option<PathBuf>,
}

pub fn search_path() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("KVARTS_THEMES_PATH") {
        return std::env::split_paths(&p).collect();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    vec![
        home.join(".config/kvarts/themes"),
        data_home.join("kvarts/themes"),
        "/usr/local/share/kvarts/themes".into(),
        "/usr/share/kvarts/themes".into(),
    ]
}

/// where "save as theme" writes
pub fn user_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/kvarts/themes")
}

/// Built-in fallback so the shell is never unthemed, even with an empty themes directory.
fn fallback() -> ThemeDef {
    let c = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    ThemeDef {
        id: DEFAULT_THEME.into(),
        meta: Meta { name: Text::Plain("Kvarts".into()), ..Default::default() },
        colors: c(&[
            ("well", "#080808"), ("sheet", "#0c0c0c"), ("paper", "#111111"), ("button", "#191919"), ("raised", "#242424"),
            ("line", "#303030"), ("plate", "#3a3a3a"), ("ink-bright", "#f2f2f2"), ("ink", "#d8d8d8"), ("dim", "#a3a3a3"),
            ("faint", "#828282"), ("accent", "#f2f2f2"), ("red", "#e2342a"), ("gold", "#c9a25e"),
            ("ink-soft", "#b5afa6"), ("ash", "#635e58"), ("neutral", "#43403d"), ("red-bright", "#f0574d"), ("gold-bright", "#dbb878"),
            ("green", "#9aa57f"), ("green-bright", "#b3bd98"), ("teal", "#7fa3a0"), ("teal-bright", "#9bbdb9"),
            ("blue", "#7d8fa3"), ("blue-bright", "#98a9bb"), ("violet", "#a5869a"), ("violet-bright", "#bfa0b4"),
            ("accent-ink", "#111111"), ("accent-soft", "#242424"), ("accent-soft-ink", "#f2f2f2"),
        ]),
        fonts: [("ui", "Onest"), ("mono", "IBM Plex Mono")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        shape: [("radius", 10.0), ("border", 1.0), ("cut", 1.0), ("latin", 1.0)].iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        settings: BTreeMap::new(),
        builtin: true,
    }
}

/// is this the name of a colour every theme has?
pub(crate) fn is_token(name: &str) -> bool {
    thread_local!(static KNOWN: Vec<String> = fallback().colors.into_keys().collect());
    KNOWN.with(|k| k.iter().any(|x| x == name))
}

/// the built-in theme as it would be drawn
pub fn standard() -> Resolved {
    let t = fallback();
    Resolved { id: t.id, colors: t.colors, fonts: t.fonts, shape: t.shape, ..Default::default() }
}

/// one theme file; its id is the one given, else the one written in it, else the name of the file
pub(crate) fn read_file(f: &std::path::Path, id: Option<String>) -> Result<ThemeDef, String> {
    let text = std::fs::read_to_string(f).map_err(|e| e.to_string())?;
    let t: File = toml::from_str(&text).map_err(|e| e.to_string())?;
    let id = id.or_else(|| t.theme.id.clone()).unwrap_or_else(|| f.file_stem().unwrap_or_default().to_string_lossy().to_string());
    let mut settings = BTreeMap::new();
    flatten("", &t.settings, &mut settings);
    // a theme written for an older Kvarts uses the old key names
    let settings = settings.into_iter().map(|(k, v)| (crate::store::moved_key(&k), v)).collect();
    Ok(ThemeDef { id, meta: t.theme, colors: t.colors, fonts: t.fonts, shape: t.shape, settings, builtin: false })
}

/// what the id of the light half of a theme ends with
pub const LIGHT: &str = "-light";

impl Themes {
    pub fn load() -> Themes {
        Self::load_with(&search_path(), crate::Rices::load())
    }
    pub fn load_from(dirs: &[PathBuf]) -> Themes {
        Self::load_with(dirs, Default::default())
    }
    /// the themes of `dirs` and those inside the rices
    pub fn load_with(dirs: &[PathBuf], rices: crate::Rices) -> Themes {
        let mut list: Vec<ThemeDef> = vec![];
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
            files.sort();
            for f in files {
                match read_file(&f, None) {
                    // earlier directory wins
                    Ok(t) if list.iter().any(|x| x.id == t.id) => {}
                    Ok(t) => list.push(t),
                    Err(e) => eprintln!("kvarts-config: theme {}: {e}", f.display()),
                }
            }
        }
        if !list.iter().any(|t| t.id == DEFAULT_THEME) {
            list.insert(0, fallback());
        }
        list.extend(rices.list.iter().flat_map(|r| [r.theme.clone(), r.light.clone()]).flatten());
        let list = list.iter().map(|t| inherit(t, &list)).collect();
        Themes { list, rices, pictures: None }
    }

    /// the light half of a theme: the one whose id is the same with `-light` after it (in a rice, `theme-light.toml`)
    pub fn light_of(&self, id: &str) -> Option<&ThemeDef> {
        let id = format!("{id}{LIGHT}");
        self.list.iter().find(|t| t.id == id)
    }

    /// is this theme only the light half of another one? It is reached by `theme.mode`, not picked from the list
    pub fn is_light_half(&self, id: &str) -> bool {
        id.strip_suffix(LIGHT).is_some_and(|base| self.list.iter().any(|t| t.id == base))
    }

    /// the theme in use: the picked one, or its light half when `theme.mode` asks for light and there is one
    pub fn chosen(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> String {
        let id = self.picked(lookup);
        // read past `default_of`: what a theme gives as defaults depends on this very answer
        let mode = lookup("theme.mode").filter(|v| !v.is_null()).or_else(|| self.rices.chosen(lookup)?.settings.get("theme.mode").cloned());
        match self.light_of(&id).filter(|_| mode.as_ref().and_then(Json::as_str) == Some("light")) {
            Some(light) => light.id.clone(),
            None => id,
        }
    }

    /// the user's choice, else the theme of the rice, else the default one
    pub fn picked(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> String {
        let own = lookup("theme.name").and_then(|v| v.as_str().map(str::to_owned)).filter(|v| !v.is_empty());
        let rice = || self.rices.chosen(lookup).and_then(|r| r.settings.get("theme.name")).and_then(|v| v.as_str().map(str::to_owned));
        own.or_else(rice).unwrap_or_else(|| DEFAULT_THEME.into())
    }

    /// what the look in use gives the settings nobody has changed, lowest first: the rice `kvarts`, the theme, the chosen rice
    fn layers(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> [Option<&BTreeMap<String, Json>>; 3] {
        let chosen = self.rices.chosen(lookup).filter(|r| r.id != crate::rice::DEFAULT_RICE);
        [
            self.rices.get(crate::rice::DEFAULT_RICE).map(|r| &r.settings),
            Some(&self.get(&self.chosen(lookup)).settings),
            chosen.map(|r| &r.settings),
        ]
    }

    /// the default the look in use gives to `key` (None: the schema default applies)
    pub fn default_of(&self, lookup: &dyn Fn(&str) -> Option<Json>, key: &str) -> Option<Json> {
        self.layers(lookup).into_iter().rev().flatten().find_map(|l| l.get(key)).cloned()
    }

    /// all of them
    pub fn defaults(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> BTreeMap<String, Json> {
        let mut out = BTreeMap::new();
        for l in self.layers(lookup).into_iter().flatten() {
            out.extend(l.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }

    /// every colour token any theme (or the built-in fallback) defines, in a stable order
    pub fn all_color_tokens(&self) -> Vec<String> {
        let mut v: Vec<String> = fallback().colors.keys().cloned().collect();
        for t in &self.list {
            for k in t.colors.keys() {
                if !v.contains(k) {
                    v.push(k.clone());
                }
            }
        }
        v
    }

    /// what one theme says about `key`, without the rices around it
    pub fn setting(&self, theme_id: &str, key: &str) -> Option<Json> {
        self.get(theme_id).settings.get(key).cloned()
    }

    pub fn get(&self, id: &str) -> &ThemeDef {
        self.list.iter().find(|t| t.id == id).or_else(|| self.list.iter().find(|t| t.id == DEFAULT_THEME)).unwrap_or(&self.list[0])
    }

    /// base theme + the user's overrides (empty string / missing = inherit)
    pub fn resolve(&self, store: &Store) -> Resolved {
        self.resolve_with(&|k| store.look(k))
    }

    /// same, reading values through a lookup (used by the Settings app to include unsaved edits). With `theme.wallpaper` on
    /// the wallpaper's colours lie between the theme's and the user's own; for them the lookup is also asked what
    /// `Store::look` answers beside plain settings.
    pub fn resolve_with(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> Resolved {
        let base = self.get(&self.chosen(lookup));
        let mut r = Resolved { id: base.id.clone(), colors: base.colors.clone(), fonts: base.fonts.clone(), shape: base.shape.clone(), light: base.meta.variant.as_deref() == Some("light"), both: self.light_of(&self.picked(lookup)).is_some() };
        // make sure every role the shell uses exists
        for (k, v) in fallback().colors.iter().filter(|(k, _)| LIKE.iter().all(|l| l.0 != k.as_str())) {
            r.colors.entry(k.clone()).or_insert_with(|| v.clone());
        }
        // a theme or a rice may ask for the wallpaper's colours itself
        let setting = |k: &str| lookup(k).filter(|v| !v.is_null()).or_else(|| self.default_of(lookup, k));
        let mode = setting("theme.wallpaper");
        if let Some(mode @ ("accent" | "all")) = mode.as_ref().and_then(Json::as_str) {
            if let Some(source) = crate::palette::wallpaper_accent(&setting) {
                let strength = setting("theme.wallpaper_strength").and_then(|v| v.as_f64()).unwrap_or(50.0);
                crate::palette::paint(&mut r.colors, &source, mode == "all", (strength / 100.0).clamp(0.0, 1.0));
            }
        }
        alike(&mut r.colors);
        for k in r.colors.clone().keys() {
            if let Some(v) = lookup(&format!("theme.colors.{k}")).and_then(|v| v.as_str().map(str::to_owned)) {
                if is_hex(&v) {
                    r.colors.insert(k.clone(), v);
                }
            }
        }
        for k in ["ui", "mono"] {
            if let Some(v) = lookup(&format!("theme.fonts.{k}")).and_then(|v| v.as_str().map(str::to_owned)) {
                if !v.trim().is_empty() {
                    r.fonts.insert(k.into(), v);
                }
            }
        }
        // a theme that does not say so (every one written before cut corners) keeps its rounded corners and has no
        // Latin words; its round corners are arcs
        for k in ["cut", "latin", "continuous"] {
            r.shape.entry(k.into()).or_insert(0.0);
        }
        for k in ["radius", "border", "cut", "latin", "continuous"] {
            // the choice between cut and rounded corners is kept as the text of the choice, "1" or "0"
            let number = |v: Json| v.as_f64().or_else(|| v.as_str().filter(|_| k == "cut").and_then(|s| s.trim().parse().ok()));
            if let Some(v) = lookup(&format!("theme.shape.{k}")).and_then(number) {
                r.shape.insert(k.into(), v);
            }
        }
        r
    }

    /// the style of the parts: that of the rice in use with the user's own `style.*` values, in the colours of `theme`
    pub fn style_with(&self, lookup: &dyn Fn(&str) -> Option<Json>, theme: &Resolved) -> crate::Style {
        let standard = self.rices.get(crate::rice::DEFAULT_RICE);
        let chosen = self.rices.chosen(lookup).filter(|r| r.id != crate::rice::DEFAULT_RICE);
        let layers: Vec<_> = [standard, chosen].into_iter().flatten().map(|r| &r.style).collect();
        // a rice or a theme may say how clear it wants to be, as it may say any other setting
        let clear = |k: &str| lookup(k).filter(|v| !v.is_null()).or_else(|| (k == crate::style::TRANSPARENCY).then(|| self.default_of(lookup, k))?);
        crate::Style::new(&layers, &clear, theme)
    }

    /// [`Themes::style_with`] as the shell gets it: the pictures of the parts in the colours of `theme`
    pub fn style_for_shell(&self, lookup: &dyn Fn(&str) -> Option<Json>, theme: &Resolved) -> crate::Style {
        let mut style = self.style_with(lookup, theme);
        if let Some(dir) = &self.pictures {
            style.draw_pictures(theme, dir).iter().for_each(|p| eprintln!("kvarts-config: style: {p}"));
        }
        style
    }

    /// Write `res` as a new user theme `<id>.toml`; returns its id.
    /// `settings`: the look settings to carry along (window frame, panel, icons, animations…)
    pub fn export(&self, res: &Resolved, display_name: &str, settings: &[(String, Json)]) -> anyhow::Result<String> {
        let id: String = display_name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect::<String>().trim_matches('-').to_string();
        anyhow::ensure!(!id.is_empty(), "empty theme name");
        let dir = user_dir();
        std::fs::create_dir_all(&dir)?;
        let head = format!("[theme]\nid = \"{id}\"\nname = \"{}\"\nauthor = \"you\"\n", display_name.trim().replace('"', ""));
        std::fs::write(dir.join(format!("{id}.toml")), file_text(&head, res, settings))?;
        Ok(id)
    }
}

/// a theme file: `head` (the `[theme]` table), then what `res` looks like and `settings`
pub(crate) fn file_text(head: &str, res: &Resolved, settings: &[(String, Json)]) -> String {
    let mut out = format!("{head}\n[colors]\n");
    for (k, v) in &res.colors {
        out += &format!("{k} = \"{v}\"\n");
    }
    out += "\n[fonts]\n";
    for (k, v) in &res.fonts {
        out += &format!("{k} = \"{}\"\n", v.replace('"', ""));
    }
    out += "\n[shape]\n";
    for (k, v) in &res.shape {
        out += &format!("{k} = {v}\n");
    }
    if !settings.is_empty() {
        out += "\n# everything else this theme sets (any setting key works)\n[settings]\n";
        for (k, v) in settings {
            if let Ok(t) = toml::Value::try_from(v) {
                out += &format!("\"{k}\" = {t}\n");
            }
        }
    }
    out
}

/// `t` with everything it does not set itself taken from the themes it `extends` (a chain of up to
/// 8; a loop or a missing parent stops it, with a message)
fn inherit(t: &ThemeDef, all: &[ThemeDef]) -> ThemeDef {
    let mut out = t.clone();
    let mut seen = vec![t.id.clone()];
    let mut next = t.meta.extends.clone();
    while let Some(pid) = next {
        if seen.contains(&pid) || seen.len() > 8 {
            eprintln!("kvarts-config: theme {}: \"extends\" goes round in a loop at {pid}", t.id);
            break;
        }
        let Some(p) = all.iter().find(|x| x.id == pid) else {
            eprintln!("kvarts-config: theme {}: extends \"{pid}\", which is not installed", t.id);
            break;
        };
        for (k, v) in &p.colors { out.colors.entry(k.clone()).or_insert_with(|| v.clone()); }
        for (k, v) in &p.fonts { out.fonts.entry(k.clone()).or_insert_with(|| v.clone()); }
        for (k, v) in &p.shape { out.shape.entry(k.clone()).or_insert(*v); }
        for (k, v) in &p.settings { out.settings.entry(k.clone()).or_insert_with(|| v.clone()); }
        if out.meta.variant.is_none() { out.meta.variant = p.meta.variant.clone(); }
        seen.push(pid);
        next = p.meta.extends.clone();
    }
    out
}

pub fn is_hex(s: &str) -> bool {
    let b = s.strip_prefix('#').unwrap_or("");
    matches!(b.len(), 3 | 6 | 8) && b.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin() -> Themes {
        Themes::load_from(&[PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes"))])
    }
    fn with<'a>(pairs: &'a [(&'a str, Json)]) -> impl Fn(&str) -> Option<Json> + 'a {
        |k| pairs.iter().find(|p| p.0 == k).map(|p| p.1.clone())
    }

    /// WCAG contrast of two `#rrggbb` colours
    fn contrast(a: &str, b: &str) -> f64 {
        let lum = |s: &str| {
            let ch = |i: usize| {
                let v = u8::from_str_radix(&s[i..i + 2], 16).unwrap() as f64 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(1) + 0.7152 * ch(3) + 0.0722 * ch(5)
        };
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_can_be_read_in_every_built_in_theme() {
        let t = builtin();
        assert!(t.list.len() >= 2);
        let ground = ["well", "sheet", "paper", "button"];
        for th in &t.list {
            let r = t.resolve_with(&with(&[("theme.name", json!(th.id))]));
            let mut pairs: Vec<(&str, &str)> = vec![("ink", "raised"), ("ink-bright", "raised"), ("dim", "raised"), ("red-bright", "raised"), ("well", "accent")];
            for bg in ground {
                pairs.extend(["faint", "dim", "ink", "ink-bright", "red-bright"].map(|text| (text, bg)));
            }
            for (text, bg) in pairs {
                let c = contrast(r.color(text), r.color(bg));
                assert!(c >= 4.5, "{}: {text} on {bg} is {c:.2}", th.id);
            }
        }
    }

    #[test]
    fn the_light_half_is_used_only_when_asked_for() {
        let def = |id: &str, well: &str| ThemeDef { id: id.into(), colors: [("well".to_string(), well.to_string())].into(), ..Default::default() };
        let t = Themes { list: vec![fallback(), def("a", "#101010"), def("a-light", "#fafafa")], ..Default::default() };
        let well = |pairs: &[(&str, Json)]| t.resolve_with(&with(pairs)).color("well").to_string();
        assert_eq!(well(&[("theme.name", json!("a"))]), "#101010");
        assert_eq!(well(&[("theme.name", json!("a")), ("theme.mode", json!("light"))]), "#fafafa");
        // a theme without one stays as it is
        assert_eq!(t.chosen(&with(&[("theme.mode", json!("light"))])), DEFAULT_THEME);
        assert!(t.is_light_half("a-light") && !t.is_light_half("a"));
    }

    #[test]
    fn text_can_be_read_with_the_colours_of_any_wallpaper() {
        let mut themes = builtin().list;
        // a light one: the built-in themes are dark
        let mut light = fallback();
        light.id = "light".into();
        for (k, v) in [("well", "#ffffff"), ("sheet", "#f7f7f7"), ("paper", "#f2f2f2"), ("button", "#eaeaea"), ("raised", "#e2e2e2"), ("ink", "#222222"), ("ink-bright", "#000000"), ("dim", "#4a4a4a"), ("faint", "#5a5a5a")] {
            light.colors.insert(k.into(), v.into());
        }
        themes.push(light);
        for th in &themes {
            for source in ["#ff0000", "#ffee00", "#00c040", "#20c0d0", "#1030ff", "#8010c0", "#5a4a3a", "#102040"] {
                for strength in [0.0, 0.5, 1.0] {
                    let mut c = th.colors.clone();
                    crate::palette::paint(&mut c, source, true, strength);
                    for bg in ["well", "sheet", "paper", "button", "raised"] {
                        for text in ["accent", "faint", "dim", "ink", "ink-bright"] {
                            // no worse than the theme itself (8 bits a channel round a little)
                            let floor = if text == "accent" { 4.5 } else { contrast(&th.colors[text], &th.colors[bg]) * 0.985 };
                            let got = contrast(&c[text], &c[bg]);
                            assert!(got >= floor, "{} with {source} at {strength}: {text} on {bg} is {got:.2}, not {floor:.2}", th.id);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn text_can_be_read_on_every_material_of_our_rices_over_any_picture() {
        let slots = crate::Slots::builtin();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let rices = crate::Rices::load_from(&[(root.join("rices"), true)], &slots);
        let ids: Vec<String> = rices.list.iter().map(|r| r.id.clone()).collect();
        assert!(ids.len() >= 2);
        let t = Themes::load_with(&[root.join("themes")], rices);
        for id in &ids {
          for mode in ["dark", "light"] {
            let own = [("rice.name", json!(id)), ("theme.mode", json!(mode))];
            let theme = t.resolve_with(&with(&own));
            let style = t.style_with(&with(&own), &theme);
            for m in crate::style::MATERIALS {
                let get = |key: &str| format!("material.{m}.{key}");
                let tint = style.text(&get("tint"));
                let part = |i: usize| u8::from_str_radix(&tint[i..i + 2], 16).unwrap() as f64;
                let kind = style.text(&get("kind"));
                let alpha = if kind == "solid" { 1.0 } else { style.num(&get("opacity")) } * part(7) / 255.0;
                // only the effect of the window manager can darken what is behind
                let dim = if ["glass", "frosted"].contains(&kind) { style.num(&get("dim")) } else { 0.0 };
                // glass holds back what is bright and leaves the rest: `toned` in kwin/glass/liquid.h
                let through = |light: f64| match kind {
                    "glass" => light / (1.0 + (light / 255.0).powi(2) * ((1.0 - dim).max(0.05).powi(-2) - 1.0)).sqrt(),
                    _ => light * (1.0 - dim),
                };
                for behind in [0.0, 64.0, 128.0, 192.0, 255.0] {
                    let mix = |i: usize| (through(behind) * (1.0 - alpha) + part(i) * alpha).round() as u8;
                    let ground = format!("#{:02x}{:02x}{:02x}", mix(1), mix(3), mix(5));
                    for text in ["ink-bright", "ink", "dim"] {
                        let c = contrast(theme.color(text), &ground);
                        assert!(c >= 4.5, "{id}: {text} on {m} over {behind} is {c:.2}");
                    }
                    // light glass and the turned colours: `toned` with `bright`, and `of` in GlassTone.qml
                    if m == "panel" && theme.light == false && style.num(&get("flip")) > 0.0 {
                        let turned = |c: &str| {
                            let v = [1, 3, 5].map(|i| u8::from_str_radix(&c[i..i + 2], 16).unwrap() as f64 / 255.0);
                            let (most, least) = (v.iter().cloned().fold(0.0, f64::max), v.iter().cloned().fold(1.0, f64::min));
                            let (l, d) = ((most + least) / 2.0, most - least);
                            let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
                            let to = (1.0 - l) * 0.8;
                            let wide = s * (1.0 - (2.0 * to - 1.0).abs());
                            v.map(|x| if d == 0.0 { to } else { to + (x - l) / d * wide } * 255.0)
                        };
                        let hex = |v: [f64; 3]| { let [r, g, b] = v.map(|x| x.round() as u8); format!("#{r:02x}{g:02x}{b:02x}") };
                        let fill = turned(&tint[..7]);
                        let lifted = 255.0 - through(255.0 - behind);
                        let ground = hex(fill.map(|f| lifted * (1.0 - alpha) + f * alpha));
                        for text in ["ink-bright", "ink", "dim", "faint", "red-bright", "accent"] {
                            let c = contrast(&hex(turned(theme.color(text))), &ground);
                            assert!(c >= 4.5, "{id}: turned {text} on light {m} over {behind} is {c:.2}");
                        }
                    }
                    // small print, and the hint of a field that lies on the material
                    if ["glass", "frosted"].contains(&kind) {
                        let fill = style.text("part.field.fill");
                        let over = u8::from_str_radix(&fill[7..9], 16).unwrap() as f64 / 255.0;
                        let on = |i: usize| (mix(i) as f64 * (1.0 - over) + u8::from_str_radix(&fill[i..i + 2], 16).unwrap() as f64 * over).round() as u8;
                        let field = format!("#{:02x}{:02x}{:02x}", on(1), on(3), on(5));
                        for (what, text, ground) in [("faint", theme.color("faint").to_string(), &ground), ("the hint of a field", style.text("part.field.hint").to_string(), &field)] {
                            let c = contrast(&text[..7], ground);
                            assert!(c >= 4.5, "{id}: {what} on {m} over {behind} is {c:.2}");
                        }
                    }
                }
            }
          }
        }
    }

    #[test]
    fn colours_a_theme_does_not_name_are_as_its_others() {
        let t = builtin();
        let r = t.resolve_with(&with(&[]));
        for (k, like) in LIKE {
            assert_eq!(r.color(k), r.color(like), "{k}");
        }
        assert_eq!(standard().colors, fallback().colors);
    }

    #[test]
    fn the_wallpaper_lies_between_the_theme_and_the_users_own_colours() {
        let file = std::env::temp_dir().join(format!("kvarts-theme-wallpaper-{}.png", std::process::id()));
        image::RgbImage::from_pixel(8, 8, image::Rgb([30, 60, 200])).save(&file).unwrap();
        let mut t = builtin();
        let mut own = t.get(DEFAULT_THEME).colors.clone();
        alike(&mut own);
        let path = ("wallpaper.path", json!(file));
        let colors = |t: &Themes, pairs: &[(&str, Json)]| t.resolve_with(&with(pairs)).colors;
        assert_eq!(colors(&t, &[path.clone()]), own, "off unless it is asked for");
        assert_eq!(colors(&t, &[("wallpaper.path", json!("/nowhere.png")), ("theme.wallpaper", json!("all"))]), own);
        let accent = colors(&t, &[path.clone(), ("theme.wallpaper", json!("accent"))]);
        assert!(accent["accent"] != own["accent"] && accent["paper"] == own["paper"]);
        let all = colors(&t, &[path.clone(), ("theme.wallpaper", json!("all")), ("theme.colors.paper", json!("#123456"))]);
        assert_eq!((all["paper"].as_str(), &all["accent"]), ("#123456", &accent["accent"]));
        assert_ne!(all["ink"], own["ink"]);
        // a theme that asks for it, and a user who does not want it
        t.list.iter_mut().find(|x| x.id == DEFAULT_THEME).unwrap().settings.insert("theme.wallpaper".into(), json!("accent"));
        assert_eq!(colors(&t, &[path.clone()]), accent);
        assert_eq!(colors(&t, &[path, ("theme.wallpaper", json!("off"))]), own);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn the_fallback_is_the_default_theme() {
        let (t, f) = (builtin(), fallback());
        let mut d = t.get(DEFAULT_THEME).clone();
        alike(&mut d.colors);
        assert_eq!((&d.colors, &d.fonts, &d.shape), (&f.colors, &f.fonts, &f.shape));
    }

    #[test]
    fn corners_are_cut_only_where_a_theme_says_so() {
        let dir = std::env::temp_dir().join(format!("kvarts-theme-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.toml"), "[theme]\nid = \"old\"\n[colors]\nink = \"#eeeeee\"\n[shape]\nradius = 4\nborder = 1\n").unwrap();
        let mut t = builtin();
        t.list.extend(Themes::load_from(&[dir.clone()]).list.into_iter().filter(|x| x.id == "old"));
        let shape = |pairs: &[(&str, Json)]| t.resolve_with(&with(pairs)).shape;
        assert_eq!(shape(&[("theme.name", json!("old"))])["cut"], 0.0, "a theme from before cut corners stays rounded");
        assert_eq!(shape(&[("theme.name", json!("charcoal"))])["cut"], 0.0);
        assert_eq!(shape(&[("theme.name", json!("charcoal"))])["latin"], 0.0);
        let own = shape(&[("theme.colors.ink", json!("#ff0000")), ("theme.shape.radius", json!(4))]);
        assert_eq!((own["cut"], own["radius"], own["latin"]), (1.0, 4.0, 1.0), "own colours and radius do not lose the cut");
        assert_eq!(shape(&[("theme.shape.cut", json!(0))])["cut"], 0.0, "the config file can round them again");
        // "save as theme" writes every number of the shape, so the saved theme looks the same
        for (v, cut) in [(json!("0"), 0.0), (json!("1"), 1.0), (json!(1), 1.0), (json!(""), 1.0), (json!("round"), 1.0)] {
            assert_eq!(shape(&[("theme.shape.cut", v.clone())])["cut"], cut, "{v}");
        }
        assert_eq!(shape(&[("theme.name", json!("charcoal")), ("theme.shape.cut", json!("1"))])["cut"], 1.0, "the user's choice wins over the theme");
        assert!(t.resolve_with(&with(&[])).shape.contains_key("cut"));
        // corners stay arcs unless a theme or the config file asks for continuous ones
        assert_eq!(shape(&[])["continuous"], 0.0);
        assert_eq!(shape(&[("theme.shape.continuous", json!(1))])["continuous"], 1.0);
        // the packages Charcoal brings are the ones of the default theme
        assert_eq!(t.get("charcoal").settings, t.get(DEFAULT_THEME).settings);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_theme_takes_what_it_does_not_set_from_the_one_it_extends() {
        let dir = std::env::temp_dir().join(format!("kvarts-theme-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = |n: &str, s: &str| std::fs::write(dir.join(n), s).unwrap();
        w("base.toml", "[theme]\nid = \"base\"\nvariant = \"dark\"\n[colors]\nwell = \"#000000\"\nink = \"#ffffff\"\n[shape]\nradius = 4\n[settings.wm]\ndeco_style = \"plain\"\n");
        w("mid.toml", "[theme]\nid = \"mid\"\nextends = \"base\"\n[colors]\nink = \"#eeeeee\"\n");
        w("top.toml", "[theme]\nid = \"top\"\nextends = \"mid\"\n[shape]\nradius = 9\n");
        w("loop.toml", "[theme]\nid = \"loop\"\nextends = \"loop\"\n[colors]\nwell = \"#111111\"\n");
        let t = Themes::load_from(&[dir.clone()]);
        let top = t.get("top");
        assert_eq!(top.colors["well"], "#000000");
        assert_eq!(top.colors["ink"], "#eeeeee", "the nearer theme wins");
        assert_eq!(top.shape["radius"], 9.0);
        assert_eq!(top.meta.variant.as_deref(), Some("dark"));
        assert_eq!(t.setting("top", "slot.decoration"), Some(json!("plain")));
        assert_eq!(t.get("loop").colors["well"], "#111111", "a loop is stopped, not followed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
