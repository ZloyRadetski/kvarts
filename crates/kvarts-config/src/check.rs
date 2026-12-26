//! `kvarts-ctl widget check`: everything the desktop would skip or refuse in a widget package, said to its author
//! with the file and the line.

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

/// Every problem of the widget package in `dir`, none if the desktop takes it as written.
pub fn widget(dir: &Path) -> Vec<Finding> {
    let mut out = vec![];
    package(dir, &mut out);
    options(&dir.join("options.toml"), &mut out);
    out
}

fn package(dir: &Path, out: &mut Vec<Finding>) {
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
    if let Some(p) = m.problem("widgets") {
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
    fn built_in_widgets_are_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/widgets");
        for dir in std::fs::read_dir(root).unwrap().flatten() {
            assert_eq!(widget(&dir.path()), vec![], "{}", dir.path().display());
        }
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
