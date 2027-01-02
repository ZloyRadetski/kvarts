//! `kvarts-ctl widget check` and `rice check`: everything the desktop would skip or refuse in a widget package or a
//! rice, said to its author with the file and the line.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::manifest::{self, Manifest};
use crate::schema::WidgetOptions;

/// the keys of a `[[field]]` that the desktop reads
const FIELD_KEYS: [&str; 18] = ["key", "kind", "title", "desc", "default", "button", "min", "max", "step", "unit", "choices", "alpha", "palette", "sources", "was", "browse", "when", "item"];

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub file: PathBuf,
    /// from 1
    pub line: Option<usize>,
    pub why: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(l) => write!(f, "{}:{l}: {}", self.file.display(), self.why),
            None => write!(f, "{}: {}", self.file.display(), self.why),
        }
    }
}

fn finding(file: &Path, line: Option<usize>, why: impl Into<String>) -> Finding {
    Finding { file: file.to_path_buf(), line, why: why.into() }
}

/// line of a byte offset
fn line_at(text: &str, offset: usize) -> usize {
    text.as_bytes().iter().take(offset).filter(|&&b| b == b'\n').count() + 1
}

fn parse_error(file: &Path, text: &str, e: &toml::de::Error) -> Finding {
    finding(file, e.span().map(|s| line_at(text, s.start)), e.message())
}

/// the line that sets `name` in the `n`th `[[table]]` (or the table's header); without a table, at the top
fn line_of(text: &str, table: Option<(&str, usize)>, name: &str) -> Option<usize> {
    let header = table.map(|(t, _)| format!("[[{t}]]"));
    let mut seen = 0;
    let mut inside = table.is_none();
    let mut start = None;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if header.as_deref().is_some_and(|h| line.starts_with(h)) {
            inside = table.is_some_and(|(_, n)| n == seen);
            seen += 1;
            if inside {
                start = Some(i + 1);
            }
        } else if inside && line.strip_prefix(name).is_some_and(|r| r.trim_start().starts_with('=')) {
            return Some(i + 1);
        }
    }
    start
}

/// the line where `a.b.c` is set, however it is divided between the `[table]` and the key
fn line_of_key(text: &str, key: &str) -> Option<usize> {
    let mut table = String::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if let Some(t) = line.strip_prefix('[').and_then(|l| l.split(']').next()) {
            table = format!("{}.", t.trim().replace('"', ""));
        } else if let Some((name, _)) = line.split_once('=') {
            if !key.is_empty() && format!("{table}{}", name.trim().replace('"', "")) == key {
                return Some(i + 1);
            }
        }
    }
    None
}

/// Damerau-Levenshtein (swapped neighbours count once)
pub fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        d[i][0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// `; did you mean "x"?` with the known name that is a slip or two away from `word`, nothing when none is
fn meant<S: AsRef<str>>(word: &str, known: impl IntoIterator<Item = S>) -> String {
    let slips = if word.chars().count() > 4 { 2 } else { 1 };
    let near = known.into_iter().map(|k| (distance(word, k.as_ref()), k.as_ref().to_string())).filter(|(d, _)| (1..=slips).contains(d)).min();
    near.map(|(_, k)| format!("; did you mean \"{k}\"?")).unwrap_or_default()
}

/// Every problem of the widget package in `dir`, none if the desktop takes it as written.
pub fn widget(dir: &Path) -> Vec<Finding> {
    let mut out = vec![];
    package_of(dir, "widgets", &mut out);
    options(&dir.join("options.toml"), &mut out);
    out
}

/// Every problem of a standalone extension package in `dir`, none if Kvarts will install and run it as written.
pub fn extension(dir: &Path) -> Vec<Finding> {
    let mut out = vec![];
    package_of(dir, "extensions", &mut out);
    for (qml, line, what) in manifest::forbidden_qml(dir) {
        out.push(finding(&qml, Some(line), format!("uses forbidden `{what}` (talk to the system through `import Kvarts`)")));
    }
    let settings = dir.join("settings.toml");
    if settings.is_file() {
        let text = std::fs::read_to_string(&settings).unwrap_or_default();
        if let Err(e) = toml::from_str::<toml::Value>(&text) {
            out.push(parse_error(&settings, &text, &e));
        }
    }
    out
}

/// Every problem of the rice in `dir`: what would be refused when it is installed, and what would be ignored later.
pub fn rice(dir: &Path) -> Vec<Finding> {
    rice_with(dir, &crate::Registry::load())
}

pub fn rice_with(dir: &Path, reg: &crate::Registry) -> Vec<Finding> {
    let mut out = vec![];
    let file = dir.join(manifest::FILE);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let written = match toml::from_str::<Manifest>(&text) {
        Ok(m) => m,
        Err(e) => return vec![parse_error(&file, &text, &e)],
    };
    for key in written.extra.keys().filter(|k| !RICE_KEYS.contains(&k.as_str())) {
        out.push(finding(&file, line_of(&text, None, key), format!("unknown key `{key}`{}", meant(key, RICE_KEYS.into_iter().chain(PACKAGE_KEYS)))));
    }
    let parses = |name: &str, out: &mut Vec<Finding>| {
        let f = dir.join(name);
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        match toml::from_str::<toml::Table>(&text) {
            Ok(_) => true,
            Err(e) => {
                out.push(parse_error(&f, &text, &e));
                false
            }
        }
    };
    let mut broken: Vec<&str> = ["settings.toml", "theme.toml", "theme-light.toml", "style.toml"].into_iter().filter(|f| !parses(f, &mut out)).collect();
    for name in ["theme.toml", "theme-light.toml"] {
        if !broken.contains(&name) && !theme_file(&dir.join(name), reg, &mut out) {
            broken.push(name);
        }
    }
    // the reader names the file first: "settings.toml: a rice cannot set …"
    let Some(r) = crate::rice::Rice::read(dir, &crate::slots::Slots::load()) else {
        return vec![finding(dir, None, format!("no {}: not a rice", manifest::FILE))];
    };
    for p in r.problems.iter().chain(&r.notes) {
        let (name, why) = p.split_once(": ").unwrap_or(("", p));
        if broken.contains(&name) {
            continue;
        }
        let f = if name.is_empty() { dir.to_path_buf() } else { dir.join(name) };
        let key = why.split('"').nth(1).unwrap_or("");
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let line = line_of_key(&text, key).or_else(|| line_of_key(&text, &format!("slots.{key}")));
        let hint = if why.ends_with("is not known here and does nothing") { meant(key, style_keys(key)) } else { String::new() };
        out.push(finding(&f, line, format!("{why}{hint}")));
    }
    if let Some(base) = r.extends.as_deref().filter(|b| *b != crate::rice::DEFAULT_RICE) {
        let installed = crate::rice::folders(&crate::packages::roots("rices")).iter().any(|(d, _)| d.file_name().is_some_and(|n| n == base));
        if !installed {
            out.push(finding(&file, line_of(&text, None, "extends"), format!("extends \"{base}\", which is not installed")));
        }
    }
    for (kind, id) in &r.packages {
        let p = dir.join("packages").join(kind).join(id);
        if kind == "widgets" {
            out.extend(widget(&p));
            continue;
        }
        let m = Manifest::read(&p).unwrap_or_default();
        for x in m.unknown_permissions() {
            out.push(finding(&p.join(manifest::FILE), None, format!("unknown permission \"{x}\"")));
        }
        for (qml, what, permission) in manifest::undeclared(&p, &m.permissions) {
            out.push(finding(&qml, None, format!("uses `{what}`, which needs the permission \"{permission}\" in {}", manifest::FILE)));
        }
    }
    // settings of a package that the rice brings are described by the package, which is not installed yet
    let own = |k: &str| k.split('.').nth(1).is_some_and(|id| crate::rice::owns(&r.id, id));
    let file = dir.join("settings.toml");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    for (k, v) in r.settings.iter().filter(|(k, _)| !own(k)) {
        // what the rice says by other files (`[slots]`, the theme, the picture) has no line here
        let line = line_of_key(&text, k);
        if let Some(why) = setting(reg, k, v) {
            if line.is_some() || reg.field(k).is_none() {
                out.push(finding(&file, line, why));
            }
        }
    }
    out
}

/// the same as one line each, with the files named from the rice's folder
pub fn rice_said(dir: &Path, reg: &crate::Registry) -> Vec<String> {
    let inside = format!("{}/", dir.display());
    rice_with(dir, reg).iter().map(|f| f.to_string().replace(&inside, "")).collect()
}

/// keys of `kvarts.toml` that only rices have, and those every package may have
const RICE_KEYS: [&str; 6] = ["kind", "extends", "theme", "wallpaper", "slots", "license"];
const PACKAGE_KEYS: [&str; 7] = ["id", "name", "version", "api", "description", "author", "source"];

/// what is wrong with `value` for the setting `key`
fn setting(reg: &crate::Registry, key: &str, value: &serde_json::Value) -> Option<String> {
    use crate::schema::Kind;
    let Some(f) = reg.field(key) else {
        let known = crate::preview::theme_override(key) || key == "theme.name" || key == "wallpaper.path";
        return (!known).then(|| format!("there is no setting \"{key}\"{}", meant(key, reg.fields().map(|f| &f.key))));
    };
    match f.kind {
        Kind::Toggle if !value.is_boolean() => Some(format!("\"{key}\" must be true or false")),
        Kind::Slider | Kind::Number => match (value.as_f64(), f.min, f.max) {
            (None, ..) => Some(format!("\"{key}\" must be a number")),
            (Some(n), Some(min), _) if n < min => Some(format!("\"{key}\" must be at least {min}")),
            (Some(n), _, Some(max)) if n > max => Some(format!("\"{key}\" must be at most {max}")),
            _ => None,
        },
        Kind::Choice if f.source.is_none() && !f.choices.is_empty() => {
            let v = value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string());
            let all: Vec<&str> = f.choices.iter().map(|c| c.value.as_str()).collect();
            (!all.contains(&v.as_str())).then(|| format!("\"{key}\" must be one of: {}", all.join(", ")))
        }
        _ => None,
    }
}

/// every key `style.toml` may have, in the shape of the unknown one
fn style_keys(unknown: &str) -> Vec<String> {
    let dots = unknown.matches('.').count();
    crate::style::keys().filter(|k| k.matches('.').count() == dots).collect()
}

/// The keys of `theme.toml` that nothing reads, and values it cannot take; false when the reader would refuse the file.
fn theme_file(file: &Path, reg: &crate::Registry, out: &mut Vec<Finding>) -> bool {
    let Ok(text) = std::fs::read_to_string(file) else { return true };
    if let Err(e) = toml::from_str::<crate::theme::File>(&text) {
        out.push(parse_error(file, &text, &e));
        return false;
    }
    let mut flat = std::collections::BTreeMap::new();
    crate::theme::flatten("", &toml::from_str(&text).unwrap_or_default(), &mut flat);
    let tokens = crate::theme::Themes::default().all_color_tokens();
    for (key, value) in &flat {
        let (section, name) = key.split_once('.').unwrap_or(("", key));
        let why = match section {
            "theme" => (!META_KEYS.contains(&name)).then(|| format!("unknown key `{name}`{}", meant(name, META_KEYS))),
            // a theme may have colours of its own; one that is a slip from a known name is the slip
            "colors" => match (meant(name, &tokens), value.as_str()) {
                (hint, _) if !hint.is_empty() && name.len() > 4 && !tokens.iter().any(|t| t == name) => Some(format!("unknown colour `{name}`{hint}")),
                (_, v) => (!v.is_some_and(crate::theme::is_hex)).then(|| format!("`{name}` must be a colour such as #a1b2c3")),
            },
            "fonts" => (!FONT_KEYS.contains(&name)).then(|| format!("unknown font `{name}`{}", meant(name, FONT_KEYS))),
            "shape" => (!SHAPE_KEYS.contains(&name)).then(|| format!("unknown key `{name}`{}", meant(name, SHAPE_KEYS))),
            // what a rice may not set is said by the reader of the rice
            "settings" => crate::rice::may_set(name).then(|| setting(reg, name, value)).flatten(),
            _ => Some(format!("unknown table or key `{key}`{}", meant(key.split('.').next().unwrap_or(key), ["theme", "colors", "fonts", "shape", "settings"]))),
        };
        if let Some(why) = why {
            out.push(finding(file, line_of_key(&text, key), why));
        }
    }
    true
}

const META_KEYS: [&str; 6] = ["id", "name", "description", "author", "variant", "extends"];
const FONT_KEYS: [&str; 2] = ["ui", "mono"];
const SHAPE_KEYS: [&str; 5] = ["radius", "border", "cut", "latin", "continuous"];

fn package_of(dir: &Path, kind: &str, out: &mut Vec<Finding>) {
    let Some(file) = manifest::file_in(dir) else {
        out.push(finding(dir, None, format!("no {}: not a package folder", manifest::FILE)));
        return;
    };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if let Err(e) = toml::from_str::<Manifest>(&text) {
        out.push(parse_error(&file, &text, &e));
        return;
    }
    let Some(m) = Manifest::read(dir) else { return };
    let at = |name: &str| line_of(&text, None, name);
    if let Some(p) = m.problem(kind) {
        out.push(finding(&file, at(if matches!(p, manifest::Problem::WrongSlot(..)) { "slot" } else { "api" }), p.to_string()));
    }
    if !Manifest::valid_id(&m.id) {
        out.push(finding(&file, at("id"), format!("\"{}\" cannot be an id (it is used as a folder name)", m.id)));
    }
    for key in m.extra.keys() {
        out.push(finding(&file, at(key), format!("unknown key `{key}`")));
    }
    for p in m.unknown_permissions() {
        out.push(finding(&file, at("permissions"), format!("unknown permission \"{p}\"")));
    }
    for (qml, what, permission) in manifest::undeclared(dir, &m.permissions) {
        out.push(finding(&qml, None, format!("uses `{what}`, which needs the permission \"{permission}\" in {}", manifest::FILE)));
    }
    if !dir.join("Main.qml").is_file() {
        out.push(finding(dir, None, "no Main.qml"));
    }
}

fn options(file: &Path, out: &mut Vec<Finding>) {
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let parsed = toml::from_str::<toml::Table>(&text).and_then(|raw| Ok((raw, toml::from_str::<WidgetOptions>(&text)?)));
    let (raw, options) = match parsed {
        Ok(p) => p,
        Err(e) => {
            out.push(parse_error(file, &text, &e));
            return;
        }
    };
    for key in raw.keys().filter(|k| *k != "field") {
        out.push(finding(file, line_of(&text, None, key), format!("unknown key `{key}` (options are `[[field]]` tables)")));
    }
    let fields = raw.get("field").and_then(|f| f.as_array()).map(Vec::as_slice).unwrap_or_default();
    for (n, f) in fields.iter().enumerate() {
        for key in f.as_table().into_iter().flat_map(|t| t.keys()).filter(|k| !FIELD_KEYS.contains(&k.as_str())) {
            out.push(finding(file, line_of(&text, Some(("field", n)), key), format!("widgets do not read `{key}`")));
        }
    }
    for i in options.checked().1 {
        out.push(finding(file, line_of(&text, Some(("field", i.field)), i.attr), i.why));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, manifest: &str, options: &str, qml: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kvarts-check-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kvarts.toml"), manifest).unwrap();
        std::fs::write(dir.join("options.toml"), options).unwrap();
        std::fs::write(dir.join("Main.qml"), qml).unwrap();
        dir
    }

    const GOOD: &str = "id = \"w\"\napi = 1\nslot = \"widget\"\n";

    fn lines(dir: &Path) -> Vec<(String, Option<usize>)> {
        let found = widget(dir);
        std::fs::remove_dir_all(dir).unwrap();
        found.into_iter().map(|f| (f.why, f.line)).collect()
    }

    #[test]
    fn distance_basics() {
        assert_eq!(distance("", ""), 0);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", "abc"), 0);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("ab", "ba"), 1, "a swap of neighbours counts once");
        assert_eq!(distance("firefox", "firefxo"), 1);
        assert_eq!(distance("привет", "привте"), 1);
    }

    #[test]
    fn built_in_widgets_are_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/widgets");
        for dir in std::fs::read_dir(root).unwrap().flatten() {
            assert_eq!(widget(&dir.path()), vec![], "{}", dir.path().display());
        }
    }

    #[test]
    fn built_in_rices_are_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // the tree's own settings, not the installed ones (which other tests move away for a moment)
        let reg = crate::Registry::load_from(&[root.join("settings")]);
        // and those the packages of the tree bring
        let subdirs = |p: std::path::PathBuf| std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir());
        let brought: Vec<String> = subdirs(root.join("packages")).flat_map(subdirs).filter_map(|p| std::fs::read_to_string(p.join("settings.toml")).ok()).collect();
        let brought = |f: &Finding| f.why.starts_with("there is no setting") && brought.iter().any(|t| t.contains(&format!("key = {}\n", f.why.trim_start_matches("there is no setting ").split(';').next().unwrap_or_default())));
        for dir in ["rices", "tests/rices"] {
            for e in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                let found: Vec<Finding> = rice_with(&e.path(), &reg).into_iter().filter(|f| !brought(f)).collect();
                assert_eq!(found, [], "{}", e.path().display());
            }
        }
    }

    #[test]
    fn a_rice_is_told_what_is_wrong_in_it() {
        let dir = package("rice", "id = \"r\"\nslot = \"rice\"\n", "", "");
        std::fs::write(dir.join("settings.toml"), "[slot]\npanel = \"kvarts\"\n[proxy.http]\npassword = \"x\"\n").unwrap();
        std::fs::create_dir_all(dir.join("packages/panels/other")).unwrap();
        std::fs::write(dir.join("packages/panels/other/kvarts.toml"), "id = \"other\"\nslot = \"panel\"\n").unwrap();
        let reg = crate::Registry::load_from(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        let said: Vec<String> = rice_with(&dir, &reg).iter().map(|f| f.to_string().replace(&dir.display().to_string(), "")).collect();
        assert!(said.iter().any(|l| l.starts_with("/settings.toml:4: ") && l.contains("proxy.http.password")), "{said:?}");
        assert!(said.iter().any(|l| l.contains("packages/panels/other")), "{said:?}");
        std::fs::write(dir.join("kvarts.toml"), "id = \"r\"\nslot = \n").unwrap();
        assert_eq!(rice_with(&dir, &reg)[0].line, Some(2));
    }

    #[test]
    fn slips_in_a_rice_are_named_with_their_line() {
        let dir = package("slips", "id = \"r\"\napi = 1\nkind = \"rice\"\nwalpaper = \"a.png\"\n[slots]\nnothing = \"x\"\n", "", "");
        let write = |f: &str, t: &str| std::fs::write(dir.join(f), t).unwrap();
        write("theme.toml", "[theme]\nnmae = \"x\"\n[colors]\nacent = \"#fff\"\nink = \"white\"\nmine = \"#000\"\n[shape]\nraduis = 2\n");
        write("style.toml", "[size]\nrwo = 40\ns1 = 999\n");
        write("settings.toml", "[anim]\nenabled = \"yes\"\nscael = 1\n");
        let reg = crate::Registry::load_from(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        let said: Vec<String> = rice_with(&dir, &reg).iter().map(|f| f.to_string().replace(&format!("{}/", dir.display()), "")).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        for (at, part) in [
            ("kvarts.toml:4: ", "did you mean \"wallpaper\""),
            ("kvarts.toml:6: ", "there is no slot \"nothing\""),
            ("theme.toml:2: ", "did you mean \"name\""),
            ("theme.toml:4: ", "did you mean \"accent\""),
            ("theme.toml:5: ", "`ink` must be a colour"),
            ("theme.toml:8: ", "did you mean \"radius\""),
            ("style.toml:2: ", "did you mean \"size.row\""),
            ("style.toml:3: ", "size.s1"),
            ("settings.toml:2: ", "must be true or false"),
            ("settings.toml:3: ", "did you mean \"anim.scale\""),
        ] {
            assert!(said.iter().any(|l| l.starts_with(at) && l.contains(part)), "{at}{part}: {said:?}");
        }
        // and that the folder has another name than the id
        assert_eq!(said.len(), 11, "{said:?}");
    }

    #[test]
    fn mistakes_are_named_with_their_line() {
        let options = "[[field]]\nkey = \"a\"\nkind = \"toggle\"\ntitel = \"A\"\n\n[[field]]\nkey = \"a\"\nkind = \"text\"\n";
        let found = lines(&package("lines", &format!("{GOOD}autor = \"x\"\n"), options, "Item { x: Media.x }"));
        let has = |part: &str, line: Option<usize>| found.iter().any(|(w, l)| w.contains(part) && *l == line);
        assert!(has("`autor`", Some(4)), "{found:?}");
        assert!(has("`titel`", Some(4)), "{found:?}");
        assert!(has("used twice", Some(7)), "{found:?}");
        assert!(has("\"media\"", None), "{found:?}");
        assert_eq!(found.len(), 4, "{found:?}");
    }

    #[test]
    fn a_file_that_does_not_parse() {
        let found = lines(&package("parse", GOOD, "[[field]]\nkey = \"a\"\nkind = \"togle\"\n", "Item {}"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, Some(3), "{found:?}");
    }
}
