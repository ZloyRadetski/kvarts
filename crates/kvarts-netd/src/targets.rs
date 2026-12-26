//! Writing the proxy into other programs' settings without trampling what the user has there.
//!
//! Every value netd writes is remembered in `~/.local/state/kvarts/proxy-applied.toml` (the value as the user had it
//! before, and a fingerprint of what netd wrote). When the proxy is switched off, or a key is no longer wanted, the old
//! value comes back, but only if the key still holds what netd wrote: a value the user changed since is theirs.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

// ---- the record ------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// which store: "gsettings", "kioslaverc", "git", "npm", "pip"
    pub target: String,
    pub section: String,
    pub key: String,
    /// the value there before netd wrote its own (absent = there was none)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
    /// fingerprint of the value netd wrote (not the value: it may hold a password)
    pub fp: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// the session environment (systemd and D-Bus) holds netd's variables
    #[serde(default)]
    pub env: bool,
    #[serde(default)]
    pub entry: Vec<Entry>,
}

impl Record {
    pub fn load(path: &Path) -> Record {
        std::fs::read_to_string(path).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_private(path, &toml::to_string_pretty(self).unwrap_or_default())
    }
}

/// FNV-1a: enough to tell "still what I wrote" from "changed since", and nothing to read a password from
pub fn fingerprint(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// create or replace a file that only its owner may read (it can hold a password); a rename, so readers never see half of it
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    // a link (dotfiles kept elsewhere) stays a link: the file it leads to is replaced
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let path = real.as_path();
    let tmp = path.with_extension("kvarts-tmp");
    {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(text.as_bytes())?;
    }
    // keep the mode of a file the user already has
    if let Ok(m) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    std::fs::rename(&tmp, path)
}

// ---- a place that holds `section.key = value` --------------------------------------------------------------------

pub trait Store {
    fn get(&mut self, section: &str, key: &str) -> Option<String>;
    fn set(&mut self, section: &str, key: &str, value: &str);
    fn unset(&mut self, section: &str, key: &str);
    /// Err = what is there could not be read: nothing may be written
    fn ready(&self) -> anyhow::Result<()> {
        Ok(())
    }
    /// write what was changed
    fn flush(&mut self) -> anyhow::Result<()>;
}

/// What to do with a key the user already has: `Take` = overwrite it and give it back later (the desktop's own proxy
/// mode), `Leave` = do not touch it (git, npm, pip: the user's own proxy wins).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Take,
    Leave,
}

/// Bring the `target` store to `want` (`(section, key, value)`; empty = nothing wanted: undo everything that was written).
/// Returns what was skipped, as log lines (no values: they may hold a password).
pub fn reconcile(store: &mut dyn Store, rec: &mut Record, target: &str, want: &[(String, String, String)], existing: Existing) -> Vec<String> {
    if let Err(e) = store.ready() {
        return vec![format!("{target}: {e:#}")];
    }
    let mut log = vec![];
    let find = |rec: &Record, s: &str, k: &str| rec.entry.iter().position(|e| e.target == target && e.section == s && e.key == k);
    // first undo what is no longer wanted
    let stale: Vec<Entry> = rec.entry.iter().filter(|e| e.target == target && !want.iter().any(|(s, k, _)| *s == e.section && *k == e.key)).cloned().collect();
    for e in stale {
        if store.get(&e.section, &e.key).is_some_and(|c| fingerprint(&c) == e.fp) {
            match &e.prev {
                Some(p) => store.set(&e.section, &e.key, p),
                None => store.unset(&e.section, &e.key),
            }
        } else {
            log.push(format!("{target}: {}.{} was changed since, left alone", e.section, e.key));
        }
        rec.entry.retain(|x| !(x.target == target && x.section == e.section && x.key == e.key));
    }
    for (s, k, v) in want {
        let cur = store.get(s, k);
        let at = find(rec, s, k);
        let ours = match (&at, &cur) {
            (Some(i), Some(c)) => fingerprint(c) == rec.entry[*i].fp,
            (Some(_), None) => true, // removed behind our back: write it again
            _ => false,
        };
        match at {
            Some(i) if !ours => {
                // the user took the key over: stop managing it
                log.push(format!("{target}: {s}.{k} was changed by the user, left alone"));
                rec.entry.remove(i);
            }
            Some(i) => {
                if cur.as_deref() != Some(v.as_str()) {
                    store.set(s, k, v);
                }
                rec.entry[i].fp = fingerprint(v);
            }
            None => {
                if cur.as_deref() == Some(v.as_str()) {
                    continue; // the same already: not ours to undo
                }
                if cur.is_some() && existing == Existing::Leave {
                    log.push(format!("{target}: {s}.{k} is set by the user, left alone"));
                    continue;
                }
                store.set(s, k, v);
                rec.entry.push(Entry { target: target.into(), section: s.clone(), key: k.clone(), prev: cur, fp: fingerprint(v) });
            }
        }
    }
    if let Err(e) = store.flush() {
        log.push(format!("{target}: {e:#}"));
    }
    log
}

// ---- INI files (kioslaverc, pip.conf, .npmrc, .gitconfig) ---------------------------------------------------------

/// A text-preserving editor for `key = value` files with `[sections]`. Section "" = the lines before the first header.
pub struct Ini {
    pub path: PathBuf,
    lines: Vec<String>,
    /// `key=value` or `key = value`
    sep: &'static str,
    /// lines of a new key are indented (git)
    indent: &'static str,
    dirty: bool,
    unreadable: Option<String>,
}

fn header(l: &str) -> Option<&str> {
    let t = l.trim();
    t.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(n, _)| n.trim())
}

/// the key of a `key = value` line (None for comments, blank lines and headers)
fn key_of(l: &str) -> Option<(&str, &str)> {
    let t = l.trim_start();
    if t.is_empty() || t.starts_with(['#', ';', '[']) {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    Some((k.trim(), v.trim()))
}

impl Ini {
    pub fn open(path: &Path, sep: &'static str, indent: &'static str) -> Ini {
        let text = std::fs::read_to_string(path);
        let unreadable = text.as_ref().err().filter(|e| e.kind() != std::io::ErrorKind::NotFound).map(|e| format!("{}: {e}", path.display()));
        Ini { path: path.to_path_buf(), unreadable, lines: text.as_deref().unwrap_or("").lines().map(str::to_string).collect(), sep, indent, dirty: false }
    }

    pub fn text(&self) -> String {
        let mut s = self.lines.join("\n");
        if !s.is_empty() {
            s.push('\n');
        }
        s
    }

    /// line range of the section's body (after its header)
    fn body(&self, section: &str) -> Option<(usize, usize)> {
        let mut start = if section.is_empty() { Some(0) } else { None };
        for (i, l) in self.lines.iter().enumerate() {
            if let Some(h) = header(l) {
                if let Some(s) = start {
                    return Some((s, i));
                }
                if h == section {
                    start = Some(i + 1);
                }
            }
        }
        start.map(|s| (s, self.lines.len()))
    }
}

impl Store for Ini {
    fn get(&mut self, section: &str, key: &str) -> Option<String> {
        let (a, b) = self.body(section)?;
        self.lines[a..b].iter().filter_map(|l| key_of(l)).find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
    }

    fn set(&mut self, section: &str, key: &str, value: &str) {
        self.dirty = true;
        let line = format!("{}{key}{}{value}", if section.is_empty() { "" } else { self.indent }, self.sep);
        match self.body(section) {
            Some((a, b)) => match (a..b).find(|&i| key_of(&self.lines[i]).is_some_and(|(k, _)| k == key)) {
                Some(i) => {
                    // keep the way the user wrote the key (indent, spacing)
                    let ind: String = self.lines[i].chars().take_while(|c| c.is_whitespace()).collect();
                    let sep = if self.lines[i].contains(" = ") { " = " } else { self.sep };
                    self.lines[i] = format!("{ind}{key}{sep}{value}");
                }
                None => {
                    // after the last content line of the section, not after the blank lines that separate it from the next
                    let mut at = b;
                    while at > a && self.lines[at - 1].trim().is_empty() {
                        at -= 1;
                    }
                    self.lines.insert(at, line);
                }
            },
            None => {
                if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(format!("[{section}]"));
                self.lines.push(line);
            }
        }
    }

    fn unset(&mut self, section: &str, key: &str) {
        let Some((a, b)) = self.body(section) else { return };
        if let Some(i) = (a..b).find(|&i| key_of(&self.lines[i]).is_some_and(|(k, _)| k == key)) {
            self.lines.remove(i);
            self.dirty = true;
            // a section that has nothing left goes too
            if !section.is_empty() {
                if let Some((a, b)) = self.body(section) {
                    if self.lines[a..b].iter().all(|l| l.trim().is_empty()) {
                        self.lines.drain(a - 1..b);
                        if a >= 2 && self.lines.get(a - 2).is_some_and(|l| l.trim().is_empty()) && self.lines.get(a - 1).is_none_or(|l| header(l).is_some() || l.trim().is_empty()) {
                            self.lines.remove(a - 2);
                        }
                    }
                }
            }
        }
    }

    fn ready(&self) -> anyhow::Result<()> {
        self.unreadable.as_ref().map_or(Ok(()), |e| Err(anyhow::anyhow!("{e}")))
    }

    fn flush(&mut self) -> anyhow::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let text = self.text();
        // a file that ends up empty is the same as none
        if text.trim().is_empty() {
            let _ = std::fs::remove_file(&self.path);
            return Ok(());
        }
        write_private(&self.path, &text)?;
        Ok(())
    }
}

// ---- GNOME: gsettings, written through dconf -------------------------------------------------------------------

/// `org.gnome.system.proxy[.http]` is the dconf path `/system/proxy/[http/]`
fn dconf_group(schema: &str) -> String {
    match schema.strip_prefix("org.gnome.system.proxy") {
        Some("") | None => "/".into(),
        Some(rest) => rest.trim_start_matches('.').to_string(),
    }
}

pub struct Gsettings {
    pending: Vec<(String, String, String)>,
    has_dconf: bool,
}

impl Gsettings {
    /// None when there is no gsettings or no such schema (a machine without GNOME's settings)
    pub fn open() -> Option<Gsettings> {
        let ok = std::process::Command::new("gsettings").args(["list-keys", crate::model::GS]).output().ok().is_some_and(|o| o.status.success());
        ok.then(|| Gsettings { pending: vec![], has_dconf: which("dconf").is_some() })
    }
}

impl Store for Gsettings {
    fn get(&mut self, section: &str, key: &str) -> Option<String> {
        let o = std::process::Command::new("gsettings").args(["get", section, key]).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn set(&mut self, section: &str, key: &str, value: &str) {
        self.pending.push((section.into(), key.into(), value.into()));
    }

    fn unset(&mut self, section: &str, key: &str) {
        // gsettings can reset a key to its default
        let _ = std::process::Command::new("gsettings").args(["reset", section, key]).status();
    }

    /// one `dconf load` with the values on its standard input (a password on a command line shows in `ps`); without
    /// dconf, one `gsettings set` per key
    fn flush(&mut self) -> anyhow::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let pending = std::mem::take(&mut self.pending);
        if self.has_dconf {
            let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (s, k, v) in &pending {
                groups.entry(dconf_group(s)).or_default().push(format!("{k}={v}"));
            }
            let mut text = String::new();
            for (g, kv) in groups {
                text.push_str(&format!("[{g}]\n{}\n\n", kv.join("\n")));
            }
            use std::io::Write;
            let mut ch = std::process::Command::new("dconf").args(["load", "/system/proxy/"]).stdin(std::process::Stdio::piped()).spawn()?;
            ch.stdin.take().unwrap().write_all(text.as_bytes())?;
            anyhow::ensure!(ch.wait()?.success(), "dconf load failed");
        } else {
            for (s, k, v) in &pending {
                anyhow::ensure!(std::process::Command::new("gsettings").args(["set", s, k, v]).status()?.success(), "gsettings set {s} {k} failed");
            }
        }
        Ok(())
    }
}

pub fn which(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(exe)).find(|f| f.is_file()))
}

/// an in-memory store, for the tests of `reconcile`
#[cfg(test)]
#[derive(Default)]
pub struct Mem(pub BTreeMap<(String, String), String>);
#[cfg(test)]
impl Store for Mem {
    fn get(&mut self, s: &str, k: &str) -> Option<String> {
        self.0.get(&(s.into(), k.into())).cloned()
    }
    fn set(&mut self, s: &str, k: &str, v: &str) {
        self.0.insert((s.into(), k.into()), v.into());
    }
    fn unset(&mut self, s: &str, k: &str) {
        self.0.remove(&(s.into(), k.into()));
    }
    fn flush(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(items: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        items.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect()
    }

    #[test]
    fn off_gives_back_what_the_user_had_and_nothing_else() {
        let mut m = Mem::default();
        m.set("Proxy Settings", "ProxyType", "0");
        m.set("Proxy Settings", "KeepMe", "x");
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "kde", &w(&[("Proxy Settings", "ProxyType", "1"), ("Proxy Settings", "httpProxy", "http://h 1")]), Existing::Take);
        assert_eq!(m.get("Proxy Settings", "ProxyType").as_deref(), Some("1"));
        assert_eq!(rec.entry.len(), 2);
        reconcile(&mut m, &mut rec, "kde", &[], Existing::Take);
        assert_eq!(m.get("Proxy Settings", "ProxyType").as_deref(), Some("0"), "the old value is back");
        assert_eq!(m.get("Proxy Settings", "httpProxy"), None, "a key that did not exist is removed");
        assert_eq!(m.get("Proxy Settings", "KeepMe").as_deref(), Some("x"));
        assert!(rec.entry.is_empty());
    }

    #[test]
    fn a_value_changed_since_is_not_touched() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "git", &w(&[("http", "proxy", "http://a:1")]), Existing::Leave);
        m.set("http", "proxy", "http://mine:9");
        let log = reconcile(&mut m, &mut rec, "git", &[], Existing::Leave);
        assert_eq!(m.get("http", "proxy").as_deref(), Some("http://mine:9"));
        assert!(log[0].contains("left alone"));
        assert!(rec.entry.is_empty());
    }

    #[test]
    fn a_user_value_that_is_there_first_is_left_alone_for_tools() {
        let mut m = Mem::default();
        m.set("http", "proxy", "http://mine:9");
        let mut rec = Record::default();
        let log = reconcile(&mut m, &mut rec, "git", &w(&[("http", "proxy", "http://ours:1")]), Existing::Leave);
        assert_eq!(m.get("http", "proxy").as_deref(), Some("http://mine:9"));
        assert!(rec.entry.is_empty(), "not recorded, so never unset");
        assert!(!log.is_empty());
        reconcile(&mut m, &mut rec, "git", &[], Existing::Leave);
        assert_eq!(m.get("http", "proxy").as_deref(), Some("http://mine:9"));
    }

    #[test]
    fn changing_the_value_keeps_the_original_to_restore() {
        let mut m = Mem::default();
        m.set("s", "k", "orig");
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "one")]), Existing::Take);
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "two")]), Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("two"));
        reconcile(&mut m, &mut rec, "t", &w(&[]), Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("orig"));
    }

    #[test]
    fn the_record_has_no_password_in_it() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "git", &w(&[("http", "proxy", "http://u:secret@h:1")]), Existing::Leave);
        let s = toml::to_string_pretty(&rec).unwrap();
        assert!(!s.contains("secret"), "{s}");
        assert_eq!(toml::from_str::<Record>(&s).unwrap(), rec);
    }

    #[test]
    fn ini_edits_keep_the_rest_of_the_file() {
        let d = std::env::temp_dir().join(format!("kvarts-netd-ini-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("kioslaverc");
        std::fs::write(&f, "[General]\nx=1\n\n[Proxy Settings]\nProxyType=0\n# note\n\n[Other]\ny=2\n").unwrap();
        let mut ini = Ini::open(&f, "=", "");
        assert_eq!(ini.get("Proxy Settings", "ProxyType").as_deref(), Some("0"));
        ini.set("Proxy Settings", "ProxyType", "1");
        ini.set("Proxy Settings", "httpProxy", "http://h 3128");
        ini.set("New", "a", "b");
        assert_eq!(ini.text(), "[General]\nx=1\n\n[Proxy Settings]\nProxyType=1\n# note\nhttpProxy=http://h 3128\n\n[Other]\ny=2\n\n[New]\na=b\n");
        ini.unset("Proxy Settings", "httpProxy");
        ini.unset("New", "a");
        assert_eq!(ini.text(), "[General]\nx=1\n\n[Proxy Settings]\nProxyType=1\n# note\n\n[Other]\ny=2\n");
        ini.flush().unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), ini.text());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn ini_top_level_section_and_created_files() {
        let d = std::env::temp_dir().join(format!("kvarts-netd-npm-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(".npmrc");
        std::fs::write(&f, "registry=https://r/\n[x]\na=1\n").unwrap();
        let mut ini = Ini::open(&f, "=", "");
        ini.set("", "proxy", "http://h:1");
        assert_eq!(ini.text(), "registry=https://r/\nproxy=http://h:1\n[x]\na=1\n");
        // a file that did not exist is removed when it ends up empty
        let g = d.join("pip.conf");
        let mut pip = Ini::open(&g, " = ", "");
        pip.set("global", "proxy", "http://h:1");
        pip.flush().unwrap();
        assert_eq!(std::fs::read_to_string(&g).unwrap(), "[global]\nproxy = http://h:1\n");
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&g).unwrap().permissions()) & 0o777, 0o600);
        let mut pip = Ini::open(&g, " = ", "");
        pip.unset("global", "proxy");
        assert_eq!(pip.text(), "");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn dconf_groups() {
        assert_eq!(dconf_group("org.gnome.system.proxy"), "/");
        assert_eq!(dconf_group("org.gnome.system.proxy.http"), "http");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn w(items: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        items.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect()
    }
    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-netd-t-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ini(text: &str, sep: &'static str, indent: &'static str) -> (Ini, PathBuf) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let d = tmpdir(&format!("ini{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let f = d.join("f");
        std::fs::write(&f, text).unwrap();
        (Ini::open(&f, sep, indent), d)
    }

    #[test]
    fn fingerprint_is_stable_distinct_and_hides_the_value() {
        assert_eq!(fingerprint(""), "cbf29ce484222325");
        assert_eq!(fingerprint("a"), "af63dc4c8601ec8c");
        assert_ne!(fingerprint("a"), fingerprint("b"));
        assert_eq!(fingerprint("secret").len(), 16);
        assert!(!fingerprint("secret").contains("secret"));
    }

    #[test]
    fn record_roundtrips_and_a_missing_or_broken_file_is_empty() {
        let d = tmpdir("rec");
        let p = d.join("sub/record.toml");
        assert_eq!(Record::load(&p), Record::default());
        let rec = Record {
            env: true,
            entry: vec![
                Entry { target: "git".into(), section: "http".into(), key: "proxy".into(), prev: Some("old".into()), fp: "ff".into() },
                Entry { target: "npm".into(), section: "".into(), key: "proxy".into(), prev: None, fp: "ee".into() },
            ],
        };
        rec.save(&p).unwrap();
        assert_eq!(Record::load(&p), rec);
        std::fs::write(&p, "this is = = not toml [").unwrap();
        assert_eq!(Record::load(&p), Record::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn record_does_not_serialise_an_absent_prev_and_old_files_load() {
        let rec = Record { env: false, entry: vec![Entry { target: "t".into(), section: "s".into(), key: "k".into(), prev: None, fp: "1".into() }] };
        assert!(!toml::to_string_pretty(&rec).unwrap().contains("prev"));
        let old: Record = toml::from_str("").unwrap();
        assert_eq!(old, Record::default());
    }

    #[test]
    fn write_private_is_0600_creates_parents_and_replaces() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmpdir("wp");
        let p = d.join("a/b/c");
        write_private(&p, "one").unwrap();
        write_private(&p, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!p.with_extension("kvarts-tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn write_private_keeps_the_mode_of_an_existing_file() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmpdir("wpm");
        let p = d.join("f");
        std::fs::write(&p, "x").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&p, "y").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "y");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_link_stays_and_an_unreadable_file_is_left_alone() {
        let d = tmpdir("wpl");
        std::fs::create_dir_all(d.join("dotfiles")).unwrap();
        let (real, link) = (d.join("dotfiles/rc"), d.join("rc"));
        std::fs::write(&real, "a").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_private(&link, "b").unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "b");
        std::fs::write(&real, b"k=\xff").unwrap();
        let mut rec = Record::default();
        let log = reconcile(&mut Ini::open(&real, "=", ""), &mut rec, "npm", &w(&[("", "proxy", "x")]), Existing::Take);
        assert_eq!(log.len(), 1);
        assert!(rec.entry.is_empty());
        assert_eq!(std::fs::read(&real).unwrap(), b"k=\xff");
        let _ = std::fs::remove_dir_all(&d);
    }

    // ---- reconcile ----

    #[test]
    fn first_write_records_prev_and_a_fingerprint_not_the_value() {
        let mut m = Mem::default();
        m.set("s", "k", "old");
        let mut rec = Record::default();
        let log = reconcile(&mut m, &mut rec, "kde", &w(&[("s", "k", "new")]), Existing::Take);
        assert!(log.is_empty());
        assert_eq!(rec.entry[0].prev.as_deref(), Some("old"));
        assert_eq!(rec.entry[0].fp, fingerprint("new"));
        assert_eq!(m.get("s", "k").as_deref(), Some("new"));
    }

    #[test]
    fn leave_does_not_touch_a_key_the_user_has() {
        let mut m = Mem::default();
        m.set("http", "proxy", "mine");
        let mut rec = Record::default();
        let log = reconcile(&mut m, &mut rec, "git", &w(&[("http", "proxy", "ours")]), Existing::Leave);
        assert_eq!(m.get("http", "proxy").as_deref(), Some("mine"));
        assert!(rec.entry.is_empty());
        assert_eq!(log.len(), 1);
        assert!(!log[0].contains("ours") && !log[0].contains("mine"), "no values in the log");
    }

    #[test]
    fn a_value_already_equal_is_not_ours_to_undo() {
        let mut m = Mem::default();
        m.set("s", "k", "v");
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "v")]), Existing::Take);
        assert!(rec.entry.is_empty());
        reconcile(&mut m, &mut rec, "t", &[], Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("v"));
    }

    #[test]
    fn repeating_the_same_want_changes_nothing() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        let want = w(&[("s", "k", "v")]);
        reconcile(&mut m, &mut rec, "t", &want, Existing::Take);
        let before = (m.0.clone(), rec.clone());
        let log = reconcile(&mut m, &mut rec, "t", &want, Existing::Take);
        assert!(log.is_empty());
        assert_eq!((m.0.clone(), rec), before);
    }

    #[test]
    fn a_changed_want_updates_and_keeps_the_original_prev() {
        let mut m = Mem::default();
        m.set("s", "k", "orig");
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "one")]), Existing::Take);
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "two")]), Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("two"));
        assert_eq!(rec.entry.len(), 1);
        assert_eq!(rec.entry[0].prev.as_deref(), Some("orig"));
        reconcile(&mut m, &mut rec, "t", &[], Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("orig"));
    }

    #[test]
    fn a_key_removed_behind_our_back_is_written_again() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        let want = w(&[("s", "k", "v")]);
        reconcile(&mut m, &mut rec, "t", &want, Existing::Take);
        m.unset("s", "k");
        reconcile(&mut m, &mut rec, "t", &want, Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("v"));
        assert_eq!(rec.entry.len(), 1);
    }

    #[test]
    fn a_key_taken_over_by_the_user_is_forgotten() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "v")]), Existing::Take);
        m.set("s", "k", "user");
        let log = reconcile(&mut m, &mut rec, "t", &w(&[("s", "k", "v2")]), Existing::Take);
        assert_eq!(m.get("s", "k").as_deref(), Some("user"));
        assert!(rec.entry.is_empty());
        assert_eq!(log.len(), 1);
    }

    #[test]
    fn targets_do_not_interfere() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "git", &w(&[("a", "k", "1")]), Existing::Leave);
        reconcile(&mut m, &mut rec, "npm", &w(&[("b", "k", "2")]), Existing::Leave);
        // undoing git leaves npm's entry alone
        reconcile(&mut m, &mut rec, "git", &[], Existing::Leave);
        assert_eq!(rec.entry.len(), 1);
        assert_eq!(rec.entry[0].target, "npm");
        assert_eq!(m.get("b", "k").as_deref(), Some("2"));
    }

    #[test]
    fn dropping_one_of_two_keys_undoes_only_that_one() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "a", "1"), ("s", "b", "2")]), Existing::Take);
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "a", "1")]), Existing::Take);
        assert_eq!(m.get("s", "a").as_deref(), Some("1"));
        assert_eq!(m.get("s", "b"), None);
        assert_eq!(rec.entry.len(), 1);
    }

    #[test]
    fn undoing_an_already_vanished_key_logs_nothing_harmful() {
        let mut m = Mem::default();
        let mut rec = Record::default();
        reconcile(&mut m, &mut rec, "t", &w(&[("s", "a", "1")]), Existing::Take);
        m.unset("s", "a");
        let log = reconcile(&mut m, &mut rec, "t", &[], Existing::Take);
        assert!(rec.entry.is_empty());
        assert_eq!(log.len(), 1, "reported as changed since");
        assert_eq!(m.get("s", "a"), None);
    }

    struct Broken;
    impl Store for Broken {
        fn get(&mut self, _: &str, _: &str) -> Option<String> {
            None
        }
        fn set(&mut self, _: &str, _: &str, _: &str) {}
        fn unset(&mut self, _: &str, _: &str) {}
        fn flush(&mut self) -> anyhow::Result<()> {
            anyhow::bail!("disk full")
        }
    }

    #[test]
    fn a_failed_flush_is_logged() {
        let mut rec = Record::default();
        let log = reconcile(&mut Broken, &mut rec, "t", &w(&[("s", "k", "v")]), Existing::Take);
        assert_eq!(log, ["t: disk full"]);
    }

    // ---- Ini ----

    #[test]
    fn ini_get_ignores_comments_and_other_sections() {
        let (mut i, d) = ini("# x=1\n; y=2\n[a]\nx = 5\n[b]\nx=7\n", "=", "");
        assert_eq!(i.get("a", "x").as_deref(), Some("5"));
        assert_eq!(i.get("b", "x").as_deref(), Some("7"));
        assert_eq!(i.get("", "x"), None, "commented keys do not count");
        assert_eq!(i.get("c", "x"), None);
        assert_eq!(i.get("a", "nope"), None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_set_keeps_the_users_spacing_and_indent() {
        let (mut i, d) = ini("[http]\n\tproxy = old\n", "=", "\t");
        i.set("http", "proxy", "new");
        assert_eq!(i.text(), "[http]\n\tproxy = new\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_new_key_uses_separator_and_indent() {
        let (mut i, d) = ini("[core]\n\tx = 1\n", " = ", "\t");
        i.set("http", "proxy", "p");
        assert_eq!(i.text(), "[core]\n\tx = 1\n\n[http]\n\tproxy = p\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_new_key_goes_before_trailing_blank_lines_of_its_section() {
        let (mut i, d) = ini("[a]\nx=1\n\n\n[b]\ny=2\n", "=", "");
        i.set("a", "z", "3");
        assert_eq!(i.text(), "[a]\nx=1\nz=3\n\n\n[b]\ny=2\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_set_on_a_missing_file_builds_it() {
        let d = tmpdir("inimissing");
        let mut i = Ini::open(&d.join("nope"), "=", "");
        assert_eq!(i.text(), "");
        i.set("s", "k", "v");
        assert_eq!(i.text(), "[s]\nk=v\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_unset_removes_an_emptied_section_and_its_separator_blank() {
        let (mut i, d) = ini("[a]\nx=1\n\n[b]\ny=2\n", "=", "");
        i.unset("b", "y");
        assert_eq!(i.text(), "[a]\nx=1\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_unset_of_a_missing_key_changes_nothing_and_does_not_dirty() {
        let (mut i, d) = ini("[a]\nx=1\n", "=", "");
        i.unset("a", "nope");
        i.unset("zzz", "x");
        assert_eq!(i.text(), "[a]\nx=1\n");
        // flush must not rewrite
        let before = std::fs::metadata(&i.path).unwrap().modified().unwrap();
        i.flush().unwrap();
        assert_eq!(std::fs::metadata(&i.path).unwrap().modified().unwrap(), before);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_unset_keeps_a_section_that_still_has_keys_or_comments_only_when_keys() {
        let (mut i, d) = ini("[a]\nx=1\ny=2\n", "=", "");
        i.unset("a", "x");
        assert_eq!(i.text(), "[a]\ny=2\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_flush_of_an_emptied_file_removes_it() {
        let (mut i, d) = ini("[a]\nx=1\n", "=", "");
        i.unset("a", "x");
        assert_eq!(i.text(), "");
        i.flush().unwrap();
        assert!(!i.path.exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_value_with_equals_sign_is_read_whole() {
        let (mut i, d) = ini("[a]\nu=http://x/?a=b\n", "=", "");
        assert_eq!(i.get("a", "u").as_deref(), Some("http://x/?a=b"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ini_header_with_spaces_and_trailing_comment_is_found() {
        assert_eq!(header("  [ Proxy Settings ]  "), Some("Proxy Settings"));
        assert_eq!(header("[a] # c"), Some("a"));
        assert_eq!(header("x=[a]"), None);
        assert_eq!(header(""), None);
    }

    #[test]
    fn key_of_cases() {
        assert_eq!(key_of("  k = v "), Some(("k", "v")));
        assert_eq!(key_of("k="), Some(("k", "")));
        assert_eq!(key_of("# k=v"), None);
        assert_eq!(key_of("; k=v"), None);
        assert_eq!(key_of("[s]"), None);
        assert_eq!(key_of(""), None);
        assert_eq!(key_of("novalue"), None);
    }

    #[test]
    fn crlf_files_do_not_break_lookup() {
        let (mut i, d) = ini("[a]\r\nx=1\r\n", "=", "");
        assert_eq!(i.get("a", "x").as_deref(), Some("1"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn dconf_group_other_schemas() {
        assert_eq!(dconf_group("org.gnome.system.proxy.socks"), "socks");
        assert_eq!(dconf_group("org.gnome.system.proxy.https"), "https");
        assert_eq!(dconf_group("something.else"), "/");
    }

    #[test]
    fn ini_through_reconcile_roundtrips_a_users_file() {
        let (mut i, d) = ini("[core]\n\teditor = vim\n", " = ", "\t");
        let mut rec = Record::default();
        reconcile(&mut i, &mut rec, "git", &w(&[("http", "proxy", "http://p:1")]), Existing::Leave);
        assert_eq!(std::fs::read_to_string(&i.path).unwrap(), "[core]\n\teditor = vim\n\n[http]\n\tproxy = http://p:1\n");
        reconcile(&mut i, &mut rec, "git", &[], Existing::Leave);
        assert_eq!(std::fs::read_to_string(&i.path).unwrap(), "[core]\n\teditor = vim\n");
        let _ = std::fs::remove_dir_all(d);
    }
}
