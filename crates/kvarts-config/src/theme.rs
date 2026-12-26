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
struct File {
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
fn flatten(prefix: &str, t: &toml::Table, out: &mut BTreeMap<String, Json>) {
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
}
impl Resolved {
    pub fn to_json(&self) -> Json {
        json!({ "name": self.id, "colors": self.colors, "fonts": self.fonts, "shape": self.shape })
    }
    pub fn color(&self, k: &str) -> &str {
        self.colors.get(k).map(String::as_str).unwrap_or("#ff00ff")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Themes {
    pub list: Vec<ThemeDef>,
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
        ]),
        fonts: [("ui", "Onest"), ("mono", "IBM Plex Mono")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        shape: [("radius", 10.0), ("border", 1.0), ("cut", 1.0), ("latin", 1.0)].iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        settings: BTreeMap::new(),
        builtin: true,
    }
}

impl Themes {
    pub fn load() -> Themes {
        Self::load_from(&search_path())
    }
    pub fn load_from(dirs: &[PathBuf]) -> Themes {
        let mut list: Vec<ThemeDef> = vec![];
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
            files.sort();
            for f in files {
                let stem = f.file_stem().unwrap().to_string_lossy().to_string();
                let parsed = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|s| toml::from_str::<File>(&s).map_err(|e| e.to_string()));
                match parsed {
                    Ok(t) => {
                        let id = t.theme.id.clone().unwrap_or(stem);
                        if list.iter().any(|x| x.id == id) {
                            continue; // earlier directory wins
                        }
                        let mut settings = BTreeMap::new();
                        flatten("", &t.settings, &mut settings);
                        // a theme written for an older Kvarts uses the old key names
                        let settings = settings.into_iter().map(|(k, v)| (crate::store::moved_key(&k), v)).collect();
                        list.push(ThemeDef { id, meta: t.theme, colors: t.colors, fonts: t.fonts, shape: t.shape, settings, builtin: false });
                    }
                    Err(e) => eprintln!("kvarts-config: theme {}: {e}", f.display()),
                }
            }
        }
        if !list.iter().any(|t| t.id == DEFAULT_THEME) {
            list.insert(0, fallback());
        }
        let list = list.iter().map(|t| inherit(t, &list)).collect();
        Themes { list }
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

    /// the default a theme gives to `key` (None: the schema default applies)
    pub fn setting(&self, theme_id: &str, key: &str) -> Option<Json> {
        self.get(theme_id).settings.get(key).cloned()
    }

    pub fn get(&self, id: &str) -> &ThemeDef {
        self.list.iter().find(|t| t.id == id).or_else(|| self.list.iter().find(|t| t.id == DEFAULT_THEME)).unwrap_or(&self.list[0])
    }

    /// base theme + the user's overrides (empty string / missing = inherit)
    pub fn resolve(&self, store: &Store) -> Resolved {
        self.resolve_with(&|k| store.get(k))
    }

    /// same, reading values through a lookup (used by the Settings app to include unsaved edits)
    pub fn resolve_with(&self, lookup: &dyn Fn(&str) -> Option<Json>) -> Resolved {
        let id = lookup("theme.name").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| DEFAULT_THEME.into());
        let base = self.get(&id);
        let mut r = Resolved { id: base.id.clone(), colors: base.colors.clone(), fonts: base.fonts.clone(), shape: base.shape.clone() };
        // make sure every role the shell uses exists
        for (k, v) in &fallback().colors {
            r.colors.entry(k.clone()).or_insert_with(|| v.clone());
        }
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
        // Latin words
        for k in ["cut", "latin"] {
            r.shape.entry(k.into()).or_insert(0.0);
        }
        for k in ["radius", "border", "cut", "latin"] {
            // the choice between cut and rounded corners is kept as the text of the choice, "1" or "0"
            let number = |v: Json| v.as_f64().or_else(|| v.as_str().filter(|_| k == "cut").and_then(|s| s.trim().parse().ok()));
            if let Some(v) = lookup(&format!("theme.shape.{k}")).and_then(number) {
                r.shape.insert(k.into(), v);
            }
        }
        r
    }

    /// Write `res` as a new user theme `<id>.toml`; returns its id.
    /// `settings`: the look settings to carry along (window frame, panel, icons, animations…)
    pub fn export(&self, res: &Resolved, display_name: &str, settings: &[(String, Json)]) -> anyhow::Result<String> {
        let id: String = display_name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect::<String>().trim_matches('-').to_string();
        anyhow::ensure!(!id.is_empty(), "empty theme name");
        let dir = user_dir();
        std::fs::create_dir_all(&dir)?;
        let mut out = format!("[theme]\nid = \"{id}\"\nname = \"{}\"\nauthor = \"you\"\n\n[colors]\n", display_name.trim().replace('"', ""));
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
        std::fs::write(dir.join(format!("{id}.toml")), out)?;
        Ok(id)
    }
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
    fn the_fallback_is_the_default_theme() {
        let (t, f) = (builtin(), fallback());
        let d = t.get(DEFAULT_THEME);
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
