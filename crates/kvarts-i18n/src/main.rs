//! kvarts-i18n — keeps translation catalogs in step with the sources.
//!
//! ```text
//! kvarts-i18n update [DIR]        collect strings into DIR/i18n/template.pot and merge it into every DIR/i18n/*.po
//! kvarts-i18n new LANG [DIR]      start DIR/i18n/LANG.po (e.g. de, pt_BR)
//! kvarts-i18n stats [DIR] [-v]    how much of each language is translated (-v: list what is missing)
//! ```
//!
//! DIR is the Kvarts source tree (default: the current folder) or a package folder. A package (a folder
//! with `kvarts.toml`) keeps its own catalogs in `<package>/i18n/`; a command run on a tree covers every
//! package inside it too, each with its own catalogs. Strings are found in
//!
//! * QML / JS: `I18n.tr("…")`, `I18n.trc("context", "…")`, `I18n.trn("one", "other", n)`;
//! * Rust: `tr("…")`, `trc("context", "…")`, `trn("one", "other", n)`, `tr_noop("…")` (also as methods), and the
//!   helpers that translate their first argument: `fs::say("…", …)`, `made("…", …)`;
//! * the scripts of Kvarts (`scripts/kvarts-…`): `tr("…")`;
//! * TOML (settings manifests, themes, package manifests): the values of `title subtitle desc label
//!   button name description`, as a string or `{ text = "…", context = "…" }`.
//!
//! A string whose English text changes gets a fresh entry; the old translation is kept as obsolete
//! (`#~`) in the catalog, so a translator can reuse it.
use anyhow::{bail, Context, Result};
use kvarts_config::i18n::{header_of, parse_po, plural_forms, write_po, Entry};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

const TOML_KEYS: [&str; 7] = ["title", "subtitle", "desc", "label", "button", "name", "description"];
const SKIP_DIRS: [&str; 6] = ["target", ".git", "node_modules", ".claude", ".trail", "i18n"];

// ---- collecting ------------------------------------------------------------------------------

/// the messages of a tree, in a stable order (files sorted, then where they appear)
#[derive(Default)]
struct Messages {
    list: Vec<Entry>,
    index: HashMap<String, usize>,
}

impl Messages {
    fn add(&mut self, ctx: Option<String>, id: String, plural: Option<String>, at: &str) {
        if id.trim().is_empty() {
            return;
        }
        let e = Entry { ctx, id, plural, ..Default::default() };
        let k = e.key();
        let i = *self.index.entry(k).or_insert_with(|| {
            self.list.push(e.clone());
            self.list.len() - 1
        });
        let m = &mut self.list[i];
        if m.plural.is_none() {
            m.plural = e.plural;
        }
        if !m.refs.iter().any(|r| r == at) {
            m.refs.push(at.to_string());
        }
    }
}

/// the Python and shell programs of Kvarts have no extension: `scripts/kvarts-…`
fn script(p: &Path) -> bool {
    p.extension().is_none() && p.parent().is_some_and(|d| d.ends_with("scripts"))
}

fn files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut v: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if !SKIP_DIRS.contains(&name) && !name.starts_with('.') {
                files(&p, out);
            }
        } else if matches!(p.extension().and_then(|e| e.to_str()), Some("qml" | "js" | "rs" | "toml")) && name != "Cargo.toml" || script(&p) {
            out.push(p);
        }
    }
}

/// a string literal at the start of `s` ("…" or '…'): its text and the rest after it
fn literal(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    let q = s.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let mut out = String::new();
    let mut it = s[1..].char_indices();
    while let Some((i, c)) = it.next() {
        match c {
            '\\' => match it.next() {
                Some((_, 'n')) => out.push('\n'),
                Some((_, 't')) => out.push('\t'),
                Some((_, o)) => out.push(o),
                None => return None,
            },
            c if c == q => return Some((out, &s[1 + i + 1..])),
            c => out.push(c),
        }
    }
    None
}

/// up to `n` string literals separated by commas
fn literals(mut s: &str, n: usize) -> Vec<String> {
    let mut v = vec![];
    while v.len() < n {
        let Some((t, rest)) = literal(s) else { break };
        v.push(t);
        let rest = rest.trim_start();
        match rest.strip_prefix(',') {
            Some(r) => s = r,
            None => break,
        }
    }
    v
}

/// calls `name(` in code (not as part of a longer name, except after a `.`)
fn calls<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = (usize, &'a str)> + 'a {
    let pat = format!("{name}(");
    let mut from = 0;
    std::iter::from_fn(move || {
        while let Some(i) = code[from..].find(&pat) {
            let at = from + i;
            from = at + pat.len();
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            return Some((at, &code[from..]));
        }
        None
    })
}

fn scan_code(code: &str, rel: &str, qml: bool, m: &mut Messages) {
    let p = if qml { "I18n." } else { "" };
    // in QML only I18n.tr…; in Rust any tr( / .tr(
    let names = [("tr", 0), ("trc", 1), ("trn", 2), ("tr_noop", 0), ("fs::say", 0), ("made", 0)];
    for (name, kind) in names {
        if qml && matches!(name, "tr_noop" | "fs::say" | "made") {
            continue;
        }
        let full = format!("{p}{name}");
        for (at, rest) in calls(code, &full) {
            if qml && code[..at].ends_with(|c: char| c.is_alphanumeric()) {
                continue;
            }
            // examples in comments are not strings of the program
            let line_start = code[..at].rfind('\n').map_or(0, |i| i + 1);
            let before = &code[line_start..at];
            // (`* ` continues a block comment; `*x = tr(…)` is a dereference)
            let b = before.trim_start();
            if before.contains("//") || b.starts_with("* ") || b == "*" {
                continue;
            }
            // the file only, no line: catalogs do not change every time code moves
            let r = rel.to_string();
            let a = literals(rest, 2);
            match (kind, a.as_slice()) {
                (0, [id, ..]) => m.add(None, id.clone(), None, &r),
                (1, [c, id]) => m.add(Some(c.clone()), id.clone(), None, &r),
                (2, [one, other]) => m.add(None, one.clone(), Some(other.clone()), &r),
                _ => {}
            }
        }
    }
}

fn scan_toml(v: &toml::Value, key: Option<&str>, rel: &str, m: &mut Messages) {
    match v {
        // (a theme's colour token can be called `button` too)
        toml::Value::String(s) if key.is_some_and(|k| TOML_KEYS.contains(&k)) && !is_color(s) => m.add(None, s.clone(), None, rel),
        toml::Value::Table(t) => {
            if key.is_some_and(|k| TOML_KEYS.contains(&k))
                && let (Some(toml::Value::String(text)), Some(toml::Value::String(ctx))) = (t.get("text"), t.get("context"))
            {
                m.add(Some(ctx.clone()), text.clone(), None, rel);
                return;
            }
            // `theme.name` among a rice's settings picks a theme by its id; only a theme's own `name` (beside `id`) is read
            let picks = key == Some("theme") && !t.contains_key("id");
            for (k, v) in t.iter().filter(|(k, _)| !(picks && *k == "name")) {
                scan_toml(v, Some(k), rel, m);
            }
        }
        toml::Value::Array(a) => a.iter().for_each(|v| scan_toml(v, key, rel, m)),
        _ => {}
    }
}

fn is_color(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// the package folders below `dir`: each is translated on its own, those that a rice carries too
fn packages(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    for p in v {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if SKIP_DIRS.contains(&name) || name.starts_with('.') {
            continue;
        }
        if p.join("kvarts.toml").is_file() {
            let carried = p.join("packages");
            out.push(p);
            packages(&carried, out);
        } else {
            packages(&p, out)
        }
    }
}

/// `dir` and the packages inside it
fn trees(dir: &Path) -> Vec<PathBuf> {
    let mut v = vec![dir.to_path_buf()];
    packages(dir, &mut v);
    v
}

/// the strings of one tree, without those of the packages inside it
fn collect(root: &Path) -> Result<Messages> {
    let mut fs = vec![];
    files(root, &mut fs);
    let mut inner = vec![];
    packages(root, &mut inner);
    fs.retain(|f| !inner.iter().any(|p| f.starts_with(p)));
    let mut m = Messages::default();
    for f in fs {
        let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy().to_string();
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        match f.extension().and_then(|e| e.to_str()) {
            Some("qml" | "js") => scan_code(&text, &rel, true, &mut m),
            // this tool's own sources only talk about the functions
            Some("rs") if !rel.contains("kvarts-i18n") && !rel.ends_with("i18n.rs") => scan_code(&text, &rel, false, &mut m),
            None => scan_code(&text, &rel, false, &mut m),
            Some("toml") => {
                let v: toml::Value = toml::from_str(&text).with_context(|| format!("{rel} is not valid TOML"))?;
                scan_toml(&v, None, &rel, &mut m);
            }
            _ => {}
        }
    }
    Ok(m)
}

// ---- catalogs --------------------------------------------------------------------------------

fn plural_header(lang: &str) -> &'static str {
    match lang.split('_').next().unwrap_or("") {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" => "nplurals=1; plural=0;",
        "fr" => "nplurals=2; plural=(n > 1);",
        "pt" if lang != "pt_PT" => "nplurals=2; plural=(n > 1);",
        "ru" | "uk" | "be" | "sr" | "hr" | "bs" => {
            "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);"
        }
        "pl" => "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
        "cs" | "sk" => "nplurals=3; plural=(n==1) ? 0 : (n>=2 && n<=4) ? 1 : 2;",
        "lt" => "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && (n%100<10 || n%100>=20) ? 1 : 2);",
        "ro" => "nplurals=3; plural=(n==1 ? 0 : (n==0 || (n%100 > 0 && n%100 < 20)) ? 1 : 2);",
        "sl" => "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);",
        "ar" => "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);",
        _ => "nplurals=2; plural=(n != 1);",
    }
}

fn header(lang: Option<&str>, old: &[(String, String)]) -> Vec<(String, String)> {
    let mut h: Vec<(String, String)> = old.iter().filter(|(k, _)| !["Language", "Content-Type", "Plural-Forms"].contains(&k.as_str())).cloned().collect();
    if let Some(l) = lang {
        h.insert(0, ("Language".into(), l.into()));
    }
    h.push(("Content-Type".into(), "text/plain; charset=UTF-8".into()));
    if let Some(l) = lang {
        h.push(("Plural-Forms".into(), plural_header(l).into()));
    }
    h
}

/// the template's messages with the translations of `old`; what `old` has beyond them stays as obsolete
fn merge(lang: &str, template: &[Entry], old: &[Entry]) -> Vec<Entry> {
    let by_key: HashMap<String, &Entry> = old.iter().filter(|e| !e.id.is_empty()).map(|e| (e.key(), e)).collect();
    let forms = plural_forms(lang);
    let mut out: Vec<Entry> = template
        .iter()
        .map(|t| {
            let mut e = t.clone();
            e.obsolete = false;
            if let Some(o) = by_key.get(&t.key()) {
                e.strs = o.strs.clone();
                e.fuzzy = o.fuzzy;
                e.notes = if t.notes.is_empty() { o.notes.clone() } else { t.notes.clone() };
            }
            let n = if e.plural.is_some() { forms } else { 1 };
            e.strs.resize(n, String::new());
            e
        })
        .collect();
    let keep: std::collections::HashSet<String> = template.iter().map(Entry::key).collect();
    out.extend(old.iter().filter(|e| !e.id.is_empty() && !keep.contains(&e.key()) && e.strs.iter().any(|s| !s.is_empty())).map(|e| {
        let mut e = e.clone();
        e.obsolete = true;
        e.refs.clear();
        e
    }));
    out
}

fn catalogs(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(dir.join("i18n"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "po"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .collect();
    v.sort();
    v
}

fn update(dir: &Path) -> Result<()> {
    // a package new to translation gets the languages of the tree it is in
    let languages: Vec<String> = catalogs(dir).into_iter().map(|(l, _)| l).collect();
    for t in trees(dir) {
        update_one(&t, &languages)?;
    }
    Ok(())
}

fn update_one(dir: &Path, languages: &[String]) -> Result<()> {
    let m = collect(dir)?;
    if m.list.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("i18n"))?;
    std::fs::write(dir.join("i18n/template.pot"), write_po(&header(None, &[]), &m.list))?;
    println!("{} strings → {}", m.list.len(), dir.join("i18n/template.pot").display());
    let mut list = catalogs(dir);
    for l in languages {
        if !list.iter().any(|(have, _)| have == l) {
            list.push((l.clone(), dir.join(format!("i18n/{l}.po"))));
        }
    }
    for (lang, path) in list {
        let old = parse_po(&std::fs::read_to_string(&path).unwrap_or_default());
        let merged = merge(&lang, &m.list, &old);
        std::fs::write(&path, write_po(&header(Some(&lang), &header_of(&old)), &merged))?;
        let (done, total) = progress(&merged);
        println!("{lang}: {done}/{total} translated");
    }
    Ok(())
}

fn progress(entries: &[Entry]) -> (usize, usize) {
    let live: Vec<_> = entries.iter().filter(|e| !e.obsolete && !e.id.is_empty()).collect();
    (live.iter().filter(|e| e.translated()).count(), live.len())
}

fn new(lang: &str, dir: &Path) -> Result<()> {
    if dir.join(format!("i18n/{lang}.po")).exists() {
        bail!("{lang} already exists — run `kvarts-i18n update`");
    }
    for t in trees(dir) {
        new_one(lang, &t)?;
    }
    Ok(())
}

fn new_one(lang: &str, dir: &Path) -> Result<()> {
    if lang.is_empty() || !lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("a language code like de, uk or pt_BR");
    }
    let path = dir.join(format!("i18n/{lang}.po"));
    let m = collect(dir)?;
    if path.exists() || m.list.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("i18n"))?;
    std::fs::write(&path, write_po(&header(Some(lang), &[]), &merge(lang, &m.list, &[])))?;
    println!("{} — {} strings to translate (Poedit, Lokalize, or any text editor)", path.display(), m.list.len());
    Ok(())
}

fn stats(dir: &Path, verbose: bool) -> Result<()> {
    for t in trees(dir) {
        println!("== {}", t.display());
        stats_one(&t, verbose)?;
    }
    Ok(())
}

fn stats_one(dir: &Path, verbose: bool) -> Result<()> {
    let m = collect(dir)?;
    for (lang, path) in catalogs(dir) {
        let merged = merge(&lang, &m.list, &parse_po(&std::fs::read_to_string(&path)?));
        let (done, total) = progress(&merged);
        println!("{lang}: {done}/{total} ({}%)", if total == 0 { 100 } else { done * 100 / total });
        if verbose {
            for e in merged.iter().filter(|e| !e.obsolete && !e.translated()) {
                println!("  {}{:?}  ({})", e.ctx.as_ref().map(|c| format!("[{c}] ")).unwrap_or_default(), e.id, e.refs.first().map(String::as_str).unwrap_or(""));
            }
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let pos: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let dir = |i: usize| PathBuf::from(pos.get(i).copied().unwrap_or("."));
    let r = match pos.first().copied() {
        Some("update") => update(&dir(1)),
        Some("new") => new(pos.get(1).copied().unwrap_or(""), &dir(2)),
        Some("stats") => stats(&dir(1), verbose),
        _ => {
            eprintln!("usage: kvarts-i18n update [DIR] | new LANG [DIR] | stats [DIR] [-v]");
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("kvarts-i18n: {e:#}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(m: &Messages) -> Vec<String> {
        m.list.iter().map(Entry::key).collect()
    }

    #[test]
    fn finds_strings_in_code() {
        let mut m = Messages::default();
        scan_code(
            r#"Text { text: I18n.tr("Search apps") }  I18n.trc("button", 'Connect')
               I18n.trn("{n} window",
                        "{n} windows", count)  Config.tr("x")  I18n.tr(dynamic)"#,
            "a.qml",
            true,
            &mut m,
        );
        assert_eq!(ids(&m), vec!["Search apps", "button\u{4}Connect", "{n} window"]);
        assert_eq!(m.list[2].plural.as_deref(), Some("{n} windows"));
        let mut r = Messages::default();
        scan_code(r#"tr("Install \"{name}\"")
            *msg = t.tr("Save") trc("window button", "Close") str("no") tr_noop("Palette")"#, "a.rs", false, &mut r);
        assert_eq!(ids(&r), vec!["Install \"{name}\"", "Save", "window button\u{4}Close", "Palette"]);
    }

    #[test]
    fn finds_strings_in_toml() {
        let v: toml::Value = toml::from_str(
            r#"
            [page]
            id = "x"
            title = "Window frame"
            [[section]]
            title = { text = "Connect", context = "section" }
              [[section.field]]
              key = "a.b"
              choices = [ { value = "none", label = "None" } ]
            "#,
        )
        .unwrap();
        let mut m = Messages::default();
        scan_toml(&v, None, "s.toml", &mut m);
        let mut got = ids(&m);
        got.sort();
        assert_eq!(got, vec!["None", "Window frame", "section\u{4}Connect"]);
    }

    #[test]
    fn merge_keeps_translations_and_obsoletes() {
        let tpl = vec![
            Entry { id: "A".into(), refs: vec!["x".into()], ..Default::default() },
            Entry { id: "{n} file".into(), plural: Some("{n} files".into()), ..Default::default() },
        ];
        let old = vec![
            Entry { id: "A".into(), strs: vec!["А".into()], ..Default::default() },
            Entry { id: "Gone".into(), strs: vec!["Ушло".into()], ..Default::default() },
            Entry { id: "Empty".into(), strs: vec!["".into()], ..Default::default() },
        ];
        let m = merge("ru", &tpl, &old);
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].strs[0].as_str(), m[0].refs.len()), ("А", 1));
        assert_eq!(m[1].strs.len(), 3); // Russian has three plural forms
        assert!(m[2].obsolete && m[2].id == "Gone");
        assert_eq!(progress(&m), (1, 2));
    }

    /// Kvarts' own Russian catalogs, the built-in packages' too, cover every string of the sources: after
    /// changing text, run `cargo run -p kvarts-i18n -- update` in the repository and translate what is new
    #[test]
    fn russian_is_complete() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut missing = vec![];
        for tree in trees(&root) {
            let m = collect(&tree).unwrap();
            let ru = parse_po(&std::fs::read_to_string(tree.join("i18n/ru.po")).unwrap_or_default());
            let at = tree.strip_prefix(&root).unwrap_or(&tree).join("i18n/ru.po");
            missing.extend(merge("ru", &m.list, &ru).iter().filter(|e| !e.obsolete && !e.translated()).map(|e| format!("{}: {:?}", at.display(), e.id)));
        }
        assert!(missing.is_empty(), "untranslated:\n{}", missing.join("\n"));
    }

    /// The UI (packages and the shell's controls) talks to the backend only through `import Kvarts`:
    /// no processes, sockets, D-Bus or KDE tools of its own, so a backend can be swapped and packages stay portable
    #[test]
    fn ui_does_not_talk_to_the_system() {
        // `Quickshell.Services.*` (tray, audio, players, battery …) and `Quickshell.Io` are the system's services:
        // they are reached through Tray, Audio, Media, Power … of the Kvarts module. `import Quickshell` and
        // `Quickshell.Wayland` (PanelWindow, layer shell) are still allowed: a known limitation, see the docs.
        const FORBIDDEN: [&str; 10] = [
            "Process {", "execDetached", "Socket {", "busctl", "qdbus", "kreadconfig", "kwriteconfig", "org.kde.",
            "import Quickshell.Services", "import Quickshell.Io",
        ];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut qml = Vec::new();
        files(&root.join("packages"), &mut qml);
        files(&root.join("shell/qml/Kvarts/Controls"), &mut qml);
        let mut bad = Vec::new();
        for f in qml.iter().filter(|f| f.extension().is_some_and(|e| e == "qml")) {
            for (n, l) in std::fs::read_to_string(f).unwrap().lines().enumerate() {
                if l.trim_start().starts_with("//") { continue }
                // KWin's decoration API is rendered by the platform, not a backend
                let mut l = l.replace("import org.kde.kwin.decoration", "");
                // the window switcher and the snap preview are drawn by KWin in its own process: there is no Kvarts module there
                if ["packages/switchers", "packages/snap"].iter().any(|d| f.starts_with(root.join(d))) {
                    l = l.replace("org.kde.kwin", "").replace("org.kde.kirigami", "");
                }
                for w in FORBIDDEN.iter().filter(|w| l.contains(**w)) {
                    bad.push(format!("{}:{}: {w}", f.strip_prefix(&root).unwrap().display(), n + 1));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "UI talks to the backend only through `import Kvarts` (Windows, Keyboard, Session, Shell …); \
             run no processes and open no sockets or D-Bus here, add it to a backend daemon and to the Kvarts QML module \
             (docs/ARCHITECTURE.md, \"API бэкенда\"):\n{}",
            bad.join("\n")
        );
    }

    /// Settings is a UI too: it asks kvarts-wmd (wm.sock) for screens and kvarts-configd for settings, and
    /// spawns no KDE tools. Allowed: `xdg-open` (show a folder in the file manager).
    #[test]
    fn settings_does_not_talk_to_the_system() {
        const FORBIDDEN: [&str; 6] = ["kscreen-doctor", "busctl", "qdbus", "kreadconfig", "kwriteconfig", "org.kde."];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../kvarts-settings/src");
        let mut rs = Vec::new();
        files(&root, &mut rs);
        let mut bad = Vec::new();
        for f in rs.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
            for (n, l) in std::fs::read_to_string(f).unwrap().lines().enumerate() {
                for w in FORBIDDEN.iter().filter(|w| l.contains(**w)) {
                    bad.push(format!("{}:{}: {w}", f.file_name().unwrap().to_string_lossy(), n + 1));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "Settings talks to the system only through kvarts-wmd (wm.sock) and kvarts-configd; \
             add the call to the daemon and a command to kvarts-proto (docs/ARCHITECTURE.md, \"API бэкенда\"):\n{}",
            bad.join("\n")
        );
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use kvarts_config::i18n::key;

    fn ids(m: &Messages) -> Vec<String> {
        m.list.iter().map(Entry::key).collect()
    }
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
    /// `{name}` placeholders of a message, sorted
    fn placeholders(s: &str) -> Vec<String> {
        let mut v = vec![];
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            let Some(j) = rest[i..].find('}') else { break };
            v.push(rest[i + 1..i + j].to_string());
            rest = &rest[i + j + 1..];
        }
        v.sort();
        v
    }

    #[test]
    fn literals_unescape_and_stop_at_the_closing_quote() {
        assert_eq!(literal(r#""a\nb\t\"c\"" rest"#), Some(("a\nb\t\"c\"".to_string(), " rest")));
        assert_eq!(literal("  'it\\'s' x"), Some(("it's".to_string(), " x")));
        assert_eq!(literal("\"ünï — ок\")"), Some(("ünï — ок".to_string(), ")")));
    }

    #[test]
    fn unterminated_or_non_literals_are_rejected() {
        assert_eq!(literal("\"open"), None);
        assert_eq!(literal("\"trailing backslash\\"), None);
        assert_eq!(literal("name"), None);
        assert_eq!(literal(""), None);
    }

    #[test]
    fn literal_list_stops_at_the_first_non_literal() {
        assert_eq!(literals(r#""a", "b", c"#, 3), vec!["a", "b"]);
        assert_eq!(literals(r#""a" "b""#, 2), vec!["a"], "no comma, no second argument");
        assert_eq!(literals(r#""a", "b", "c""#, 2), vec!["a", "b"]);
        assert!(literals("x", 2).is_empty());
    }

    #[test]
    fn calls_are_whole_names_only() {
        let code = "tr(\"a\") my_tr(\"b\") x.tr(\"c\") retr(\"d\") tr (\"e\")";
        let found: Vec<&str> = calls(code, "tr").map(|(_, r)| r.split(')').next().unwrap()).collect();
        assert_eq!(found, vec!["\"a\"", "\"c\""]);
    }

    #[test]
    fn comments_do_not_produce_messages() {
        let mut m = Messages::default();
        scan_code("// tr(\"commented\")\n * tr(\"block\")\nlet a = tr(\"real\"); // tr(\"after\")\n", "a.rs", false, &mut m);
        assert_eq!(ids(&m), vec!["real"]);
    }

    #[test]
    fn dynamic_and_malformed_calls_are_skipped() {
        let mut m = Messages::default();
        scan_code(r#"tr(name) trc("only context") trn("one") tr() tr("ok")"#, "a.rs", false, &mut m);
        assert_eq!(ids(&m), vec!["ok"]);
    }

    #[test]
    fn qml_only_counts_the_i18n_object() {
        let mut m = Messages::default();
        scan_code(r#"tr("plain") Foo.tr("foreign") I18n.tr("mine") xI18n.tr("glued")"#, "a.qml", true, &mut m);
        assert_eq!(ids(&m), vec!["mine"]);
    }

    #[test]
    fn tr_noop_marks_strings_in_rust_but_not_qml() {
        let mut r = Messages::default();
        scan_code(r#"tr_noop("Marked")"#, "a.rs", false, &mut r);
        assert_eq!(ids(&r), vec!["Marked"]);
        let mut q = Messages::default();
        scan_code(r#"I18n.tr_noop("Marked")"#, "a.qml", true, &mut q);
        assert!(q.list.is_empty());
    }

    #[test]
    fn a_message_used_twice_keeps_both_files_and_the_plural() {
        let mut m = Messages::default();
        m.add(None, "{n} file".into(), None, "a.qml");
        m.add(None, "{n} file".into(), Some("{n} files".into()), "b.qml");
        m.add(None, "{n} file".into(), None, "b.qml");
        assert_eq!(m.list.len(), 1);
        assert_eq!(m.list[0].refs, vec!["a.qml", "b.qml"]);
        assert_eq!(m.list[0].plural.as_deref(), Some("{n} files"));
    }

    #[test]
    fn same_text_in_two_contexts_is_two_messages() {
        let mut m = Messages::default();
        m.add(Some("button".into()), "Connect".into(), None, "a");
        m.add(Some("section".into()), "Connect".into(), None, "a");
        m.add(None, "Connect".into(), None, "a");
        assert_eq!(m.list.len(), 3);
    }

    #[test]
    fn blank_ids_are_ignored() {
        let mut m = Messages::default();
        m.add(None, "".into(), None, "a");
        m.add(None, "  \n".into(), None, "a");
        assert!(m.list.is_empty());
    }

    #[test]
    fn a_theme_picked_by_a_rice_is_not_a_string() {
        let mut m = Messages::default();
        scan_toml(&toml::from_str("[theme]\nname = \"charcoal-cut\"").unwrap(), None, "settings.toml", &mut m);
        assert!(m.list.is_empty());
    }

    #[test]
    fn toml_scanning_ignores_other_keys_and_colours() {
        let v: toml::Value = toml::from_str(
            r##"
            id = "not translated"
            key = "dock.margin"
            button = "#262628"
            label = "Real label"
            [[field]]
            default = "nothing"
            desc = "A description"
            "##,
        )
        .unwrap();
        let mut m = Messages::default();
        scan_toml(&v, None, "x.toml", &mut m);
        let mut got = ids(&m);
        got.sort();
        assert_eq!(got, vec!["A description", "Real label"]);
    }

    #[test]
    fn colour_detection() {
        for c in ["#fff", "#ffff", "#ffffff", "#ffffffff", "#AbC123"] {
            assert!(is_color(c), "{c}");
        }
        for c in ["fff", "#ff", "#fffff", "#gggggg", "", "#"] {
            assert!(!is_color(c), "{c}");
        }
    }

    #[test]
    fn plural_headers_agree_with_the_runtime_forms() {
        for lang in ["en", "ru", "uk", "pl", "cs", "sk", "lt", "ro", "sl", "ar", "ja", "zh", "ko", "fr", "pt_BR", "pt_PT", "de", "es", "tr"] {
            let h = plural_header(lang);
            let n: usize = h.strip_prefix("nplurals=").unwrap().split(';').next().unwrap().parse().unwrap();
            assert_eq!(n, plural_forms(lang), "{lang}: {h}");
        }
    }

    #[test]
    fn russian_plural_header_is_the_gettext_one() {
        assert!(plural_header("ru").contains("n%10==1 && n%100!=11"));
        assert_eq!(plural_header("ru_RU"), plural_header("ru"));
        assert_eq!(plural_header("en"), "nplurals=2; plural=(n != 1);");
    }

    #[test]
    fn header_puts_language_first_and_replaces_stale_fields() {
        let old = vec![("Language".to_string(), "xx".to_string()), ("Plural-Forms".into(), "old".into()), ("Project-Id-Version".into(), "1".into())];
        let h = header(Some("ru"), &old);
        assert_eq!(h[0], ("Language".to_string(), "ru".to_string()));
        assert_eq!(h.iter().filter(|(k, _)| k == "Language").count(), 1);
        assert_eq!(h.iter().filter(|(k, _)| k == "Plural-Forms").count(), 1);
        assert!(h.iter().any(|(k, v)| k == "Project-Id-Version" && v == "1"));
        assert!(h.iter().any(|(k, v)| k == "Content-Type" && v.contains("UTF-8")));
        let t = header(None, &old);
        assert!(!t.iter().any(|(k, _)| k == "Language" || k == "Plural-Forms"), "the template has neither");
    }

    #[test]
    fn merge_keeps_fuzzy_flag_and_prefers_template_notes() {
        let tpl = vec![Entry { id: "A".into(), notes: vec!["new note".into()], ..Default::default() }, Entry { id: "B".into(), ..Default::default() }];
        let old = vec![
            Entry { id: "A".into(), strs: vec!["а".into()], notes: vec!["old".into()], fuzzy: true, ..Default::default() },
            Entry { id: "B".into(), strs: vec!["б".into()], notes: vec!["kept".into()], ..Default::default() },
        ];
        let m = merge("ru", &tpl, &old);
        assert!(m[0].fuzzy && !m[0].translated(), "fuzzy translations do not count");
        assert_eq!(m[0].notes, vec!["new note"]);
        assert_eq!(m[1].notes, vec!["kept"]);
    }

    #[test]
    fn merge_resizes_plural_translations_to_the_language() {
        let tpl = vec![Entry { id: "{n} x".into(), plural: Some("{n} xs".into()), ..Default::default() }];
        let old = vec![Entry { id: "{n} x".into(), strs: vec!["a".into(), "b".into()], ..Default::default() }];
        assert_eq!(merge("ru", &tpl, &old)[0].strs, vec!["a", "b", ""]);
        assert_eq!(merge("en", &tpl, &old)[0].strs.len(), 2);
        assert_eq!(merge("ja", &tpl, &old)[0].strs, vec!["a"]);
    }

    #[test]
    fn merge_does_not_keep_untranslated_leftovers_and_distinguishes_contexts() {
        let tpl = vec![Entry { ctx: Some("c".into()), id: "A".into(), ..Default::default() }];
        let old = vec![
            Entry { id: "A".into(), strs: vec!["без контекста".into()], ..Default::default() },
            Entry { id: "Empty".into(), strs: vec![String::new()], ..Default::default() },
        ];
        let m = merge("ru", &tpl, &old);
        assert_eq!(m.len(), 2, "the empty leftover is dropped");
        assert_eq!(m[0].strs, vec![""], "the translation of the context-free A is not this message's");
        assert!(m[1].obsolete && m[1].id == "A");
    }

    #[test]
    fn merge_is_idempotent() {
        let tpl = vec![Entry { id: "A".into(), ..Default::default() }, Entry { id: "{n} x".into(), plural: Some("{n} xs".into()), ..Default::default() }];
        let old = vec![Entry { id: "A".into(), strs: vec!["а".into()], ..Default::default() }, Entry { id: "Gone".into(), strs: vec!["г".into()], ..Default::default() }];
        let once = merge("ru", &tpl, &old);
        let twice = merge("ru", &tpl, &once);
        assert_eq!(once, twice);
    }

    #[test]
    fn progress_counts_only_live_translated_messages() {
        let e = |id: &str, s: &str| Entry { id: id.into(), strs: vec![s.into()], ..Default::default() };
        let mut obs = e("o", "x");
        obs.obsolete = true;
        let mut fz = e("f", "x");
        fz.fuzzy = true;
        let list = vec![e("a", "x"), e("b", ""), fz, obs];
        assert_eq!(progress(&list), (1, 3));
    }

    #[test]
    fn the_template_covers_exactly_the_strings_in_the_sources() {
        let pot = parse_po(&std::fs::read_to_string(root().join("i18n/template.pot")).expect("i18n/template.pot"));
        let have: std::collections::BTreeSet<String> = pot.iter().filter(|e| !e.id.is_empty() && !e.obsolete).map(Entry::key).collect();
        let m = collect(&root()).unwrap();
        let want: std::collections::BTreeSet<String> = m.list.iter().map(Entry::key).collect();
        let missing: Vec<_> = want.difference(&have).collect();
        let stale: Vec<_> = have.difference(&want).collect();
        assert!(missing.is_empty() && stale.is_empty(), "template.pot is out of date, run `cargo run -p kvarts-i18n -- update`\nmissing: {missing:?}\nstale: {stale:?}");
    }

    #[test]
    fn every_template_message_is_translated_into_russian() {
        let pot = parse_po(&std::fs::read_to_string(root().join("i18n/template.pot")).unwrap());
        let ru = parse_po(&std::fs::read_to_string(root().join("i18n/ru.po")).unwrap());
        let ru: HashMap<String, &Entry> = ru.iter().filter(|e| !e.obsolete).map(|e| (e.key(), e)).collect();
        let mut bad = vec![];
        for t in pot.iter().filter(|e| !e.id.is_empty() && !e.obsolete) {
            match ru.get(&t.key()) {
                Some(r) if r.translated() => {}
                Some(_) => bad.push(format!("untranslated or fuzzy: {:?}", t.id)),
                None => bad.push(format!("absent from ru.po: {:?}", t.id)),
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn russian_translations_keep_the_placeholders_of_the_original() {
        let ru = parse_po(&std::fs::read_to_string(root().join("i18n/ru.po")).unwrap());
        let mut bad = vec![];
        for e in ru.iter().filter(|e| !e.id.is_empty() && !e.obsolete && e.translated()) {
            let want = placeholders(&e.id);
            for (i, s) in e.strs.iter().enumerate() {
                // a plural's first form may spell the number out ("один файл"); the others must keep it
                let mut got = placeholders(s);
                let mut expect = want.clone();
                if e.plural.is_some() && i == 0 {
                    got.retain(|p| expect.contains(p));
                    expect.retain(|p| got.contains(p));
                }
                if got != expect {
                    bad.push(format!("{:?} -> {:?} ({got:?} vs {expect:?})", e.id, s));
                }
            }
        }
        assert!(bad.is_empty(), "placeholders differ:\n{}", bad.join("\n"));
    }

    #[test]
    fn russian_plural_entries_have_three_forms_and_no_duplicates() {
        let ru = parse_po(&std::fs::read_to_string(root().join("i18n/ru.po")).unwrap());
        let mut seen = std::collections::HashSet::new();
        for e in ru.iter().filter(|e| !e.obsolete && !e.id.is_empty()) {
            assert!(seen.insert(e.key()), "duplicate {:?}", e.id);
            if e.plural.is_some() {
                assert_eq!(e.strs.len(), 3, "{:?}", e.id);
            } else {
                assert_eq!(e.strs.len(), 1, "{:?}", e.id);
            }
        }
        let h = header_of(&ru);
        assert!(h.iter().any(|(k, v)| k == "Language" && v == "ru"));
        assert!(h.iter().any(|(k, v)| k == "Plural-Forms" && v.starts_with("nplurals=3")));
    }

    #[test]
    fn the_template_has_no_duplicates_and_plural_messages_have_a_plural() {
        let pot = parse_po(&std::fs::read_to_string(root().join("i18n/template.pot")).unwrap());
        let mut seen = std::collections::HashSet::new();
        for e in pot.iter().filter(|e| !e.id.is_empty()) {
            assert!(seen.insert(e.key()), "duplicate {:?}", e.id);
            if e.plural.is_some() {
                assert!(e.id.contains("{n}") || e.plural.as_ref().unwrap().contains("{n}"), "{:?}", e.id);
            }
        }
        assert!(seen.len() > 100);
    }

    #[test]
    fn po_round_trips_through_write_and_parse() {
        let entries = vec![
            Entry { id: "Quote \" and \\ and\nnewline".into(), strs: vec!["Кавычка \"".into()], refs: vec!["a.qml".into()], ..Default::default() },
            Entry { ctx: Some("button".into()), id: "Close".into(), strs: vec!["Закрыть".into()], ..Default::default() },
            Entry { id: "{n} x".into(), plural: Some("{n} xs".into()), strs: vec!["а".into(), "б".into(), "в".into()], ..Default::default() },
        ];
        let text = write_po(&header(Some("ru"), &[]), &entries);
        let back = parse_po(&text);
        let body: Vec<&Entry> = back.iter().filter(|e| !e.id.is_empty()).collect();
        assert_eq!(body.len(), 3);
        for (a, b) in entries.iter().zip(body) {
            assert_eq!((&a.ctx, &a.id, &a.plural, &a.strs), (&b.ctx, &b.id, &b.plural, &b.strs));
        }
        assert_eq!(header_of(&back).iter().find(|(k, _)| k == "Language").map(|(_, v)| v.as_str()), Some("ru"));
        assert_eq!(key(Some("button"), "Close"), "button\u{4}Close");
    }
}
