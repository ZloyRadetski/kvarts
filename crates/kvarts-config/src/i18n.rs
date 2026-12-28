//! Translations. Text is written in English where it is used — `title = "Window frame"` in a manifest,
//! `I18n.tr("Search apps")` in QML, `tr("Install")` in Rust — and translated by gettext catalogs:
//! one `<lang>.po` file per language, editable in any PO editor (Poedit, Lokalize, Weblate).
//!
//! Catalogs are looked up in this order, the first that has a string wins:
//!
//! 1. `~/.local/share/kvarts/i18n/<lang>.po` — the user's own fixes and additions;
//! 2. Kvarts' catalogs: `$KVARTS_I18N_DIR`, `~/.local/share/kvarts/i18n.d`, `<data dir>/kvarts/i18n.d`;
//! 3. every package's and every rice's `i18n/<lang>.po` (a package translates its own strings).
//!
//! `pt_BR` falls back to `pt`, then to the English text itself. Placeholders are `{name}`
//! (see [`fill`]); plurals use the language's forms in the usual gettext order (see [`plural_index`]).
//! `kvarts-i18n` collects the strings from the sources and keeps the catalogs up to date.
use serde_json::{json, Map, Value as Json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, RwLock},
    time::SystemTime,
};

// ---- PO files --------------------------------------------------------------------------------

/// one message of a catalog
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub ctx: Option<String>,
    pub id: String,
    pub plural: Option<String>,
    /// translations: one, or one per plural form
    pub strs: Vec<String>,
    /// `#:` where the string is used
    pub refs: Vec<String>,
    /// `#.` notes for translators
    pub notes: Vec<String>,
    pub fuzzy: bool,
    /// `#~` — no longer used by the sources, kept so the translation is not lost
    pub obsolete: bool,
}

impl Entry {
    pub fn key(&self) -> String {
        key(self.ctx.as_deref(), &self.id)
    }
    pub fn translated(&self) -> bool {
        !self.fuzzy && !self.strs.is_empty() && self.strs.iter().all(|s| !s.is_empty())
    }
}

/// catalog key: gettext's `context \x04 id`
pub fn key(ctx: Option<&str>, id: &str) -> String {
    match ctx {
        Some(c) if !c.is_empty() => format!("{c}\u{4}{id}"),
        _ => id.to_string(),
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// parses a PO file; the header (empty msgid) is returned as the first entry when present
pub fn parse_po(text: &str) -> Vec<Entry> {
    #[derive(PartialEq, Clone, Copy)]
    enum F {
        None,
        Ctx,
        Id,
        Plural,
        Str(usize),
    }
    let mut out = vec![];
    let mut e = Entry::default();
    let mut field = F::None;
    let mut started = false;
    let flush = |e: &mut Entry, started: &mut bool, out: &mut Vec<Entry>| {
        if *started {
            out.push(std::mem::take(e));
        }
        *e = Entry::default();
        *started = false;
    };
    for raw in text.lines() {
        let mut line = raw.trim();
        let mut obsolete = false;
        if let Some(rest) = line.strip_prefix("#~") {
            line = rest.trim();
            obsolete = true;
        }
        if line.is_empty() {
            continue;
        }
        if let Some(c) = line.strip_prefix('#') {
            // a comment after a message starts the next one
            if started && field != F::None {
                flush(&mut e, &mut started, &mut out);
                field = F::None;
            }
            if let Some(r) = c.strip_prefix(':') {
                e.refs.extend(r.split_whitespace().map(String::from));
            } else if let Some(n) = c.strip_prefix('.') {
                e.notes.push(n.trim().to_string());
            } else if let Some(f) = c.strip_prefix(',') {
                e.fuzzy |= f.split(',').any(|f| f.trim() == "fuzzy");
            }
            continue;
        }
        let (kw, rest) = match line.find(|c: char| c.is_whitespace()) {
            Some(i) if !line.starts_with('"') => (&line[..i], &line[i..]),
            _ => ("", line),
        };
        let new_field = match kw {
            "msgctxt" => Some(F::Ctx),
            "msgid" => Some(F::Id),
            "msgid_plural" => Some(F::Plural),
            k if k.starts_with("msgstr") => {
                let n = k.strip_prefix("msgstr[").and_then(|n| n.strip_suffix(']')).and_then(|n| n.parse().ok()).unwrap_or(0);
                Some(F::Str(n))
            }
            _ => None,
        };
        if let Some(nf) = new_field {
            // msgctxt or msgid after a msgstr: a new message
            if matches!(nf, F::Ctx | F::Id) && matches!(field, F::Str(_)) || (nf == F::Id && field == F::Id) {
                flush(&mut e, &mut started, &mut out);
            }
            field = nf;
            started = true;
            e.obsolete |= obsolete;
        }
        let s = unquote(rest);
        match field {
            F::Ctx => e.ctx.get_or_insert_with(String::new).push_str(&s),
            F::Id => e.id.push_str(&s),
            F::Plural => e.plural.get_or_insert_with(String::new).push_str(&s),
            F::Str(n) => {
                if e.strs.len() <= n {
                    e.strs.resize(n + 1, String::new());
                }
                e.strs[n].push_str(&s);
            }
            F::None => {}
        }
    }
    flush(&mut e, &mut started, &mut out);
    out
}

/// writes a PO file: `header` lines (`Language: ru`, …) then the entries
pub fn write_po(header: &[(String, String)], entries: &[Entry]) -> String {
    let mut out = String::from("msgid \"\"\nmsgstr \"\"\n");
    for (k, v) in header {
        out.push_str(&format!("{}\n", quote(&format!("{k}: {v}\n"))));
    }
    for e in entries {
        out.push('\n');
        let p = if e.obsolete { "#~ " } else { "" };
        for n in &e.notes {
            out.push_str(&format!("#. {n}\n"));
        }
        if !e.refs.is_empty() && !e.obsolete {
            out.push_str(&format!("#: {}\n", e.refs.join(" ")));
        }
        if e.fuzzy {
            out.push_str("#, fuzzy\n");
        }
        if let Some(c) = &e.ctx {
            out.push_str(&format!("{p}msgctxt {}\n", quote(c)));
        }
        out.push_str(&format!("{p}msgid {}\n", quote(&e.id)));
        if let Some(pl) = &e.plural {
            out.push_str(&format!("{p}msgid_plural {}\n", quote(pl)));
            let n = e.strs.len().max(2);
            for i in 0..n {
                out.push_str(&format!("{p}msgstr[{i}] {}\n", quote(e.strs.get(i).map(String::as_str).unwrap_or(""))));
            }
        } else {
            out.push_str(&format!("{p}msgstr {}\n", quote(e.strs.first().map(String::as_str).unwrap_or(""))));
        }
    }
    out
}

/// `Key: value` lines of a PO header entry
pub fn header_of(entries: &[Entry]) -> Vec<(String, String)> {
    entries
        .iter()
        .find(|e| e.id.is_empty() && e.ctx.is_none())
        .and_then(|e| e.strs.first())
        .map(|h| h.lines().filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect())
        .unwrap_or_default()
}

// ---- languages -------------------------------------------------------------------------------

/// `pt_BR.UTF-8` → `["pt_BR", "pt"]`, `ru` → `["ru"]`, `C`/empty → `[]` (English)
pub fn candidates(lang: &str) -> Vec<String> {
    let base: String = lang.split(['.', '@']).next().unwrap_or("").replace('-', "_");
    if base.is_empty() || base == "C" || base == "POSIX" || base == "en" {
        return vec![];
    }
    let mut v = vec![base.clone()];
    if let Some((l, _)) = base.split_once('_') {
        v.push(l.to_string());
    }
    v.retain(|l| l != "en");
    v
}

/// number of plural forms a language has (gettext order of msgstr[])
pub fn plural_forms(lang: &str) -> usize {
    match lang.split('_').next().unwrap_or("") {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" => 1,
        "ru" | "uk" | "be" | "sr" | "hr" | "bs" | "pl" | "cs" | "sk" | "lt" => 3,
        "ro" => 3,
        "sl" => 4,
        "ar" => 6,
        _ => 2,
    }
}

/// which msgstr[] to use for `n` (the standard gettext Plural-Forms of each language)
pub fn plural_index(lang: &str, n: u64) -> usize {
    let (m10, m100) = (n % 10, n % 100);
    match lang.split('_').next().unwrap_or("") {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" => 0,
        "fr" | "pt" if !lang.starts_with("pt_PT") => (n > 1) as usize,
        "ru" | "uk" | "be" | "sr" | "hr" | "bs" => {
            if m10 == 1 && m100 != 11 {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
        "pl" => {
            if n == 1 {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
        "cs" | "sk" => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        "lt" => {
            if m10 == 1 && m100 != 11 {
                0
            } else if m10 >= 2 && !(10..20).contains(&m100) {
                1
            } else {
                2
            }
        }
        "ro" => {
            if n == 1 {
                0
            } else if n == 0 || (1..20).contains(&m100) {
                1
            } else {
                2
            }
        }
        "sl" => match m100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        "ar" => match n {
            0 => 0,
            1 => 1,
            2 => 2,
            _ if (3..=10).contains(&m100) => 3,
            _ if m100 >= 11 => 4,
            _ => 5,
        },
        _ => (n != 1) as usize,
    }
}

/// replaces `{name}` with values: `fill("{n} windows", &[("n", &3)])`
pub fn fill(s: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = s.to_string();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), &v.to_string());
    }
    out
}

// ---- catalogs --------------------------------------------------------------------------------

/// all translations of one language, merged from every catalog folder
#[derive(Debug, Default)]
pub struct Catalog {
    /// the language asked for (as given, e.g. `ru` or `pt_BR`)
    pub lang: String,
    msgs: HashMap<String, Vec<String>>,
    /// the catalog files read, with their times: a change of any means reloading
    files: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Catalog {
    /// English: no translations
    pub fn english() -> Self {
        Catalog { lang: "en".into(), ..Default::default() }
    }

    /// reads `<lang>.po` (and its fallbacks) from `dirs`, the first dir winning
    pub fn load(lang: &str, dirs: &[PathBuf]) -> Self {
        let mut c = Catalog { lang: lang.to_string(), ..Default::default() };
        for l in candidates(lang) {
            for d in dirs {
                let f = d.join(format!("{l}.po"));
                let Ok(text) = std::fs::read_to_string(&f) else { continue };
                c.files.push((f.clone(), mtime(&f)));
                for e in parse_po(&text) {
                    if e.id.is_empty() || e.obsolete || !e.translated() {
                        continue;
                    }
                    c.msgs.entry(e.key()).or_insert(e.strs);
                }
            }
        }
        c
    }

    pub fn len(&self) -> usize {
        self.msgs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.msgs.is_empty()
    }

    /// did any catalog file change (or appear) since loading?
    pub fn stale(&self, dirs: &[PathBuf]) -> bool {
        let now: Vec<_> = candidates(&self.lang)
            .iter()
            .flat_map(|l| dirs.iter().map(move |d| d.join(format!("{l}.po"))))
            .filter(|f| f.is_file())
            .map(|f| {
                let t = mtime(&f);
                (f, t)
            })
            .collect();
        now != self.files
    }

    pub fn get(&self, ctx: Option<&str>, id: &str) -> Option<&str> {
        self.msgs.get(&key(ctx, id)).and_then(|v| v.first()).map(String::as_str)
    }
    pub fn tr(&self, id: &str) -> String {
        self.get(None, id).unwrap_or(id).to_string()
    }
    pub fn trc(&self, ctx: &str, id: &str) -> String {
        self.get(Some(ctx), id).unwrap_or(id).to_string()
    }
    /// plural: `one` and `other` are the English forms
    pub fn trn(&self, one: &str, other: &str, n: u64) -> String {
        match self.msgs.get(one) {
            Some(forms) if !forms.is_empty() => {
                let i = plural_index(&self.lang, n).min(forms.len() - 1);
                forms[i].clone()
            }
            _ => (if n == 1 { one } else { other }).to_string(),
        }
    }

    /// for the shell: `{lang, plural: [form of 0, 1, … 199], messages: {key: "str" | ["one", "few", …]}}`.
    /// Every plural rule depends only on n below 200 or on n % 100, so the table is the whole rule:
    /// n ≥ 200 uses entry 100 + n % 100 — no second copy of the rules in JavaScript.
    pub fn to_json(&self) -> Json {
        let mut m = Map::new();
        for (k, v) in &self.msgs {
            m.insert(k.clone(), if v.len() == 1 { json!(v[0]) } else { json!(v) });
        }
        let plural: Vec<usize> = (0..200).map(|n| plural_index(&self.lang, n)).collect();
        json!({ "lang": self.lang, "plural": plural, "messages": m })
    }
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// catalog folders, highest priority first (see the module docs)
pub fn dirs() -> Vec<PathBuf> {
    let data = crate::packages::data_home();
    let mut v = vec![data.join("kvarts/i18n")];
    if let Some(d) = std::env::var_os("KVARTS_I18N_DIR") {
        v.push(d.into());
    }
    v.push(data.join("kvarts/i18n.d"));
    for d in std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':').filter(|d| !d.is_empty()) {
        v.push(Path::new(d).join("kvarts/i18n.d"));
    }
    // a rice names and describes itself and its theme; the packages inside it come with their kinds
    for kind in crate::packages::SHELL_KINDS.into_iter().chain(["rices"]) {
        for (root, _) in crate::packages::roots(kind) {
            let Ok(rd) = std::fs::read_dir(&root) else { continue };
            let mut pkgs: Vec<_> = rd.flatten().map(|e| e.path().join("i18n")).filter(|p| p.is_dir()).collect();
            pkgs.sort();
            v.extend(pkgs);
        }
    }
    v.dedup();
    v
}

// ---- the process-wide language ---------------------------------------------------------------

fn current_slot() -> &'static RwLock<Arc<Catalog>> {
    static CUR: OnceLock<RwLock<Arc<Catalog>>> = OnceLock::new();
    CUR.get_or_init(|| RwLock::new(Arc::new(load_cached(&crate::lang()))))
}

fn load_cached(lang: &str) -> Catalog {
    if candidates(lang).is_empty() {
        Catalog::english()
    } else {
        Catalog::load(lang, &dirs())
    }
}

/// a catalog for `lang`, cached and reloaded when its files change
pub fn catalog(lang: &str) -> Arc<Catalog> {
    {
        let cur = current_slot().read().unwrap();
        if cur.lang == lang {
            return cur.clone();
        }
    }
    static OTHERS: OnceLock<Mutex<HashMap<String, Arc<Catalog>>>> = OnceLock::new();
    let mut others = OTHERS.get_or_init(Default::default).lock().unwrap();
    if let Some(c) = others.get(lang) {
        return c.clone();
    }
    let c = Arc::new(load_cached(lang));
    others.insert(lang.to_string(), c.clone());
    c
}

/// sets the language this process translates to (and reloads its catalogs)
pub fn set_lang(lang: &str) {
    *current_slot().write().unwrap() = Arc::new(load_cached(lang));
}

/// reloads the current language if a catalog file changed; true if it did
pub fn refresh() -> bool {
    let cur = current();
    if cur.stale(&dirs()) {
        set_lang(&cur.lang.clone());
        return true;
    }
    false
}

pub fn current() -> Arc<Catalog> {
    current_slot().read().unwrap().clone()
}

/// the language the interface is shown in: the `locale.lang` setting, else the environment
/// (`ru_RU.UTF-8` → `ru_RU`)
pub fn ui_lang(setting: Option<&str>) -> String {
    match setting.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => l.split(['.', '@']).next().unwrap_or(l).to_string(),
        None => crate::lang(),
    }
}

/// writes the current language's catalog for the shell (`I18n` in QML reads it and follows changes);
/// written to a temporary file and renamed, so a reader never sees half a file
pub fn write_json(path: &Path) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.part");
    std::fs::write(&tmp, current().to_json().to_string())?;
    std::fs::rename(tmp, path)
}

/// marks text for `kvarts-i18n` that is translated later (stored as English, shown through `Text`)
pub const fn tr_noop(id: &'static str) -> &'static str {
    id
}

/// translates English text to the current language
pub fn tr(id: &str) -> String {
    current().tr(id)
}
/// same, for a string that needs a context to tell it from another of the same English text
pub fn trc(ctx: &str, id: &str) -> String {
    current().trc(ctx, id)
}
/// plural: `trn("{n} window", "{n} windows", n)` (fill `{n}` afterwards)
pub fn trn(one: &str, other: &str, n: u64) -> String {
    current().trn(one, other, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RU: &str = r#"
msgid ""
msgstr ""
"Language: ru\n"
"Plural-Forms: nplurals=3;\n"

#: settings/66-windows.toml
msgid "Window frame"
msgstr "Рамка окон"

msgctxt "verb"
msgid "Close"
msgstr "Закрыть"

msgid "{n} window"
msgid_plural "{n} windows"
msgstr[0] "{n} окно"
msgstr[1] "{n} окна"
msgstr[2] "{n} окон"

#, fuzzy
msgid "Draft"
msgstr "Черновик"

msgid "Multi"
"line"
msgstr "Много"
"строк \"в кавычках\"\n"

#~ msgid "Old"
#~ msgstr "Старое"
"#;

    #[test]
    fn parses_po() {
        let e = parse_po(RU);
        assert_eq!(e.len(), 7);
        assert_eq!(header_of(&e).iter().find(|(k, _)| k == "Language").unwrap().1, "ru");
        assert_eq!(e[1].refs, vec!["settings/66-windows.toml"]);
        assert_eq!(e[2].key(), "verb\u{4}Close");
        assert_eq!(e[3].strs.len(), 3);
        assert!(e[4].fuzzy && !e[4].translated());
        assert_eq!(e[5].id, "Multiline");
        assert_eq!(e[5].strs[0], "Многострок \"в кавычках\"\n");
        assert!(e[6].obsolete);
    }

    #[test]
    fn writes_what_it_reads() {
        let e = parse_po(RU);
        let h = header_of(&e);
        let body: Vec<_> = e.into_iter().filter(|e| !e.id.is_empty()).collect();
        let again = parse_po(&write_po(&h, &body));
        assert_eq!(header_of(&again), h);
        assert_eq!(again[1..].to_vec(), body);
    }

    #[test]
    fn looks_up_with_fallbacks() {
        let dir = std::env::temp_dir().join(format!("kvarts-i18n-{}", std::process::id()));
        let (user, core) = (dir.join("user"), dir.join("core"));
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&core).unwrap();
        std::fs::write(core.join("ru.po"), RU).unwrap();
        std::fs::write(user.join("ru.po"), "msgid \"Window frame\"\nmsgstr \"Рамка\"\n").unwrap();
        let c = Catalog::load("ru_RU.UTF-8", &[user.clone(), core.clone()]);
        assert_eq!(c.tr("Window frame"), "Рамка"); // the user's catalog wins
        assert_eq!(c.trc("verb", "Close"), "Закрыть");
        assert_eq!(c.tr("Close"), "Close"); // no context, no translation
        assert_eq!(c.tr("Draft"), "Draft"); // fuzzy is not used
        assert_eq!(c.tr("Old"), "Old");
        assert_eq!(fill(&c.trn("{n} window", "{n} windows", 21), &[("n", &21)]), "21 окно");
        assert_eq!(fill(&c.trn("{n} window", "{n} windows", 3), &[("n", &3)]), "3 окна");
        assert_eq!(fill(&c.trn("{n} window", "{n} windows", 11), &[("n", &11)]), "11 окон");
        assert!(!c.stale(&[user.clone(), core.clone()]));
        let en = Catalog::load("de", &[user, core]);
        assert_eq!(en.trn("{n} window", "{n} windows", 2), "{n} windows");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn plural_table_is_the_whole_rule() {
        for lang in ["en", "fr", "ru", "pl", "cs", "lt", "ro", "sl", "ar", "ja"] {
            for n in 200..2000u64 {
                assert_eq!(plural_index(lang, n), plural_index(lang, 100 + n % 100), "{lang} {n}");
            }
        }
    }

    #[test]
    fn languages() {
        assert_eq!(candidates("pt_BR.UTF-8"), vec!["pt_BR", "pt"]);
        assert_eq!(candidates("en"), Vec::<String>::new());
        assert_eq!(candidates("en_GB.UTF-8"), vec!["en_GB"]); // British spelling, if someone writes it
        assert_eq!(candidates("C"), Vec::<String>::new());
        assert_eq!((plural_index("en", 1), plural_index("en", 0)), (0, 1));
        assert_eq!((plural_index("fr", 0), plural_index("fr", 2)), (0, 1));
        assert_eq!([1, 2, 5, 11, 22, 112].map(|n| plural_index("ru", n)), [0, 1, 2, 2, 1, 2]);
        assert_eq!([1, 2, 5, 22, 25].map(|n| plural_index("pl", n)), [0, 1, 2, 1, 2]);
        assert_eq!(plural_index("ja", 5), 0);
    }
}
