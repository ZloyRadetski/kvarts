//! Desktop entries (`.desktop` files): the installed applications, which of them opens a kind of file
//! (`mimeapps.list`) and which start with the session (`autostart`). One reader for every part of Kvarts.
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    env_path("HOME").unwrap_or_default()
}

/// `$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`: the user's own first
pub fn data_dirs() -> Vec<PathBuf> {
    let mut v = vec![env_path("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))];
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    v.extend(dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    v
}

/// `$XDG_CONFIG_HOME`, then `$XDG_CONFIG_DIRS`
pub fn config_dirs() -> Vec<PathBuf> {
    let mut v = vec![config_home()];
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    v.extend(dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    v
}

pub fn config_home() -> PathBuf {
    env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

/// The keys of the `[Desktop Entry]` group, as written (`Name[ru]` stays its own key).
#[derive(Debug, Clone, Default)]
pub struct Keys(BTreeMap<String, String>);

impl Keys {
    pub fn parse(text: &str) -> Keys {
        let mut map = BTreeMap::new();
        let mut inside = false;
        for l in text.lines().map(str::trim) {
            if l.starts_with('[') {
                inside = l == "[Desktop Entry]";
            } else if inside && !l.starts_with('#') {
                if let Some((k, v)) = l.split_once('=') {
                    map.entry(k.trim().to_string()).or_insert_with(|| v.trim().to_string());
                }
            }
        }
        Keys(map)
    }

    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }

    /// `Name[ru_RU]`, else `Name[ru]`, else `Name`
    pub fn local(&self, k: &str, lang: &str) -> Option<&str> {
        let full = lang.split(['.', '@']).next().unwrap_or("");
        let short = full.split('_').next().unwrap_or("");
        [format!("{k}[{full}]"), format!("{k}[{short}]")].iter().find_map(|x| self.get(x)).or_else(|| self.get(k))
    }

    pub fn yes(&self, k: &str) -> bool {
        self.get(k).is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }

    /// a `;` separated list
    pub fn list(&self, k: &str) -> Vec<String> {
        self.get(k).map(|v| v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Entry {
    /// the desktop-file id: the path below `applications/` with `/` as `-` (`org.kde.dolphin.desktop`)
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub generic: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub mimes: Vec<String>,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub wm_class: String,
    pub terminal: bool,
    /// not shown in menus (`NoDisplay`), still able to open files
    pub no_display: bool,
    /// deleted for this user (`Hidden`)
    pub hidden: bool,
    pub keys: Keys,
}

impl Entry {
    pub fn from_text(text: &str, id: &str, path: &Path, lang: &str) -> Option<Entry> {
        let k = Keys::parse(text);
        if k.get("Type").is_some_and(|t| t != "Application") {
            return None;
        }
        let name = k.local("Name", lang)?.to_string();
        Some(Entry {
            id: id.to_string(),
            path: path.to_path_buf(),
            generic: k.local("GenericName", lang).unwrap_or_default().to_string(),
            comment: k.local("Comment", lang).unwrap_or_default().to_string(),
            icon: k.get("Icon").unwrap_or_default().to_string(),
            exec: k.get("Exec").unwrap_or_default().to_string(),
            mimes: k.list("MimeType"),
            categories: k.list("Categories"),
            keywords: k.local("Keywords", lang).map(|s| s.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()).unwrap_or_default(),
            wm_class: k.get("StartupWMClass").unwrap_or_default().to_string(),
            terminal: k.yes("Terminal"),
            no_display: k.yes("NoDisplay"),
            hidden: k.yes("Hidden"),
            name,
            keys: k,
        })
    }

    /// may it run on this desktop (`OnlyShowIn`, `NotShowIn` against `$XDG_CURRENT_DESKTOP`)
    pub fn for_this_desktop(&self) -> bool {
        let ours: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Kvarts".into()).split(':').map(str::to_lowercase).collect();
        let has = |l: Vec<String>| l.iter().any(|d| ours.contains(&d.to_lowercase()));
        let only = self.keys.list("OnlyShowIn");
        (only.is_empty() || has(only)) && !has(self.keys.list("NotShowIn"))
    }

    /// is the program of `TryExec` there (no `TryExec` = yes)
    pub fn installed(&self) -> bool {
        match self.keys.get("TryExec").filter(|t| !t.is_empty()) {
            None => true,
            Some(t) if t.contains('/') => Path::new(t).exists(),
            Some(t) => in_path(t),
        }
    }

    /// the program it runs: the file name of `Exec`'s first word, past `env VAR=x`
    pub fn program(&self) -> Option<String> {
        exec_program(&self.exec)
    }

    /// `Exec` without the field codes (`%u`, `%F` …): the command as a person would type it
    pub fn command(&self) -> String {
        self.exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect::<Vec<_>>().join(" ")
    }
}

fn in_path(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

/// the program a command line runs: skips `env VAR=x` and the path
pub fn exec_program(exec: &str) -> Option<String> {
    let mut words = exec.split_whitespace().map(|w| w.trim_matches('"'));
    let mut w = words.next()?;
    if w == "env" || w.ends_with("/env") {
        w = words.find(|w| !w.contains('=') && !w.starts_with('-'))?;
    }
    let base = w.rsplit('/').next()?;
    if base.is_empty() || base.starts_with('%') { None } else { Some(base.to_string()) }
}

/// Every application, the user's copy of an entry hiding the system's (also when the copy is `Hidden` or
/// `NoDisplay`: callers decide what to show). Sorted by name.
pub fn applications(lang: &str) -> Vec<Entry> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for base in data_dirs() {
        let root = base.join("applications");
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let Some(rel) = p.strip_prefix(&root).ok().and_then(|r| r.to_str()).filter(|r| r.ends_with(".desktop")) else { continue };
                let id = rel.replace('/', "-");
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(e) = std::fs::read_to_string(&p).ok().and_then(|t| Entry::from_text(&t, &id, &p, lang)) {
                    out.push(e);
                }
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// the file of a desktop-file id
pub fn find(id: &str) -> Option<PathBuf> {
    if id.is_empty() || id.contains("..") || id.starts_with('/') {
        return None;
    }
    data_dirs().into_iter().find_map(|base| {
        let root = base.join("applications");
        let direct = root.join(id);
        if direct.is_file() {
            return Some(direct);
        }
        // `kde-foo.desktop` may be `kde/foo.desktop`
        let mut parts = id.splitn(2, '-');
        let (dir, rest) = (parts.next()?, parts.next()?);
        Some(root.join(dir).join(rest)).filter(|p| p.is_file())
    })
}

pub fn entry(id: &str, lang: &str) -> Option<Entry> {
    let p = find(id)?;
    Entry::from_text(&std::fs::read_to_string(&p).ok()?, id, &p, lang)
}

// ---- which application opens what (mimeapps.list) ------------------------------------------------------------

/// The `mimeapps.list` files in the order they count: the desktop's own before the general one, the user's first.
fn mimeapps_files() -> Vec<PathBuf> {
    let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(str::to_lowercase).collect();
    let mut v = vec![];
    for dir in config_dirs().into_iter().chain(data_dirs().into_iter().map(|d| d.join("applications"))) {
        for d in &desktops {
            v.push(dir.join(format!("{d}-mimeapps.list")));
        }
        v.push(dir.join("mimeapps.list"));
    }
    v
}

/// the ids a group of a `mimeapps.list` gives a type
fn group_ids(text: &str, group: &str, mime: &str) -> Vec<String> {
    let mut inside = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == group;
        } else if inside {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == mime {
                    return v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
                }
            }
        }
    }
    vec![]
}

/// The application that opens `mime`: the first `[Default Applications]` entry that is installed,
/// else the most suited installed application that declares the type (what `xdg-mime query default` gives).
pub fn default_for(mime: &str, apps: &[Entry]) -> Option<String> {
    let usable = |id: &str| apps.iter().any(|a| a.id == id && !a.hidden);
    for f in mimeapps_files() {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        if let Some(id) = group_ids(&text, "[Default Applications]", mime).into_iter().find(|id| usable(id)) {
            return Some(id);
        }
    }
    apps.iter().find(|a| !a.hidden && a.mimes.iter().any(|m| m == mime)).map(|a| a.id.clone())
}

/// Make `id` the application of every type in `mimes`, in the user's `mimeapps.list`; the rest of the file stays.
pub fn set_default(mimes: &[&str], id: &str) -> std::io::Result<()> {
    let path = config_home().join("mimeapps.list");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::create_dir_all(config_home())?;
    crate::store::write_atomic(&path, &set_default_in(&text, mimes, id)).map_err(std::io::Error::other)
}

fn set_default_in<'a>(text: &str, mimes: &[&'a str], id: &str) -> String {
    const GROUP: &str = "[Default Applications]";
    let mut out: Vec<String> = vec![];
    let mut inside = false;
    let mut had_group = false;
    let mut done: HashSet<&'a str> = HashSet::new();
    let flush = |out: &mut Vec<String>, done: &mut HashSet<&'a str>| {
        for m in mimes {
            if done.insert(m) {
                out.push(format!("{m}={id};"));
            }
        }
    };
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside {
                // the group ends: what it did not have yet goes at its end, before the blank lines
                let blank = out.iter().rev().take_while(|l| l.trim().is_empty()).count();
                let tail = out.split_off(out.len() - blank);
                flush(&mut out, &mut done);
                out.extend(tail);
            }
            inside = t == GROUP;
            had_group |= inside;
        } else if inside {
            if let Some(m) = t.split_once('=').map(|(k, _)| k.trim()).and_then(|k| mimes.iter().find(|m| **m == k)) {
                if done.insert(m) {
                    out.push(format!("{m}={id};"));
                }
                continue;
            }
        }
        out.push(l.to_string());
    }
    if inside {
        flush(&mut out, &mut done);
    }
    if !had_group {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(GROUP.to_string());
        flush(&mut out, &mut done);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

// ---- the terminal (xdg-terminal-exec's `xdg-terminals.list`) -------------------------------------------------

/// the terminal emulators that are installed
pub fn terminals(apps: &[Entry]) -> Vec<&Entry> {
    apps.iter().filter(|a| !a.hidden && a.installed() && a.categories.iter().any(|c| c == "TerminalEmulator")).collect()
}

fn terminals_lists() -> Vec<PathBuf> {
    let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(str::to_lowercase).collect();
    let mut v = vec![];
    for dir in config_dirs() {
        for d in &desktops {
            v.push(dir.join(format!("{d}-xdg-terminals.list")));
        }
        v.push(dir.join("xdg-terminals.list"));
    }
    v
}

/// The terminal to open: the first installed one `xdg-terminals.list` names, else the first installed terminal.
pub fn terminal(apps: &[Entry]) -> Option<String> {
    let have = terminals(apps);
    for f in terminals_lists() {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            // `id.desktop`, optionally with `:action`; `-id` excludes, ignored here
            let id = l.split(':').next().unwrap_or(l);
            if have.iter().any(|a| a.id == id) {
                return Some(id.to_string());
            }
        }
    }
    have.first().map(|a| a.id.clone())
}

/// The program of that terminal.
pub fn terminal_program(apps: &[Entry]) -> Option<String> {
    let id = terminal(apps)?;
    apps.iter().find(|a| a.id == id).and_then(Entry::program)
}

/// Put `id` first in the user's `xdg-terminals.list`, keeping the rest of the list after it.
pub fn set_terminal(id: &str) -> std::io::Result<()> {
    let path = config_home().join("xdg-terminals.list");
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines = vec![id.to_string()];
    lines.extend(old.lines().filter(|l| l.trim().split(':').next() != Some(id) && !l.trim().is_empty()).map(str::to_owned));
    crate::store::write_atomic(&path, &(lines.join("\n") + "\n")).map_err(std::io::Error::other)
}

// ---- the session's autostart --------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Autostart {
    /// file name in an `autostart` folder
    pub id: String,
    pub name: String,
    pub command: String,
    pub icon: String,
    pub enabled: bool,
    /// a file of the system (`/etc/xdg/autostart`): it can be switched off, not deleted
    pub system: bool,
}

pub fn autostart_dir() -> PathBuf {
    config_home().join("autostart")
}

/// What starts with the session on this desktop: the user's entries and the system's (a user entry with the same
/// name replaces the system's). Entries for other desktops, or whose program is missing, are left out.
pub fn autostart(lang: &str) -> Vec<Autostart> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (i, dir) in config_dirs().into_iter().map(|d| d.join("autostart")).enumerate() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
        paths.sort();
        for p in paths {
            let id = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(e) = std::fs::read_to_string(&p).ok().and_then(|t| Entry::from_text(&t, &id, &p, lang)) else { continue };
            let system = i > 0 || config_dirs().iter().skip(1).any(|d| d.join("autostart").join(&id).is_file());
            if !e.for_this_desktop() || !e.installed() {
                continue;
            }
            let off = e.hidden || e.keys.get("X-GNOME-Autostart-enabled").is_some_and(|v| v.eq_ignore_ascii_case("false"));
            out.push(Autostart { command: e.command(), name: e.name.clone(), icon: e.icon.clone(), enabled: !off, system, id });
        }
    }
    out.sort_by(|a, b| a.system.cmp(&b.system).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

fn safe_id(id: &str) -> std::io::Result<&str> {
    if id.ends_with(".desktop") && !id.contains('/') && !id.starts_with('.') {
        Ok(id)
    } else {
        Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not an autostart entry"))
    }
}

/// `key=value` set in the `[Desktop Entry]` group of `text` (added when missing)
fn with_key(text: &str, key: &str, value: &str) -> String {
    let mut out = vec![];
    let mut inside = false;
    let mut set = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside && !set {
                out.push(format!("{key}={value}"));
                set = true;
            }
            inside = t == "[Desktop Entry]";
        } else if inside && t.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            if !set {
                out.push(format!("{key}={value}"));
                set = true;
            }
            continue;
        }
        out.push(l.to_string());
    }
    if !set {
        if !text.contains("[Desktop Entry]") {
            out.insert(0, "[Desktop Entry]".into());
        }
        out.push(format!("{key}={value}"));
    }
    out.join("\n") + "\n"
}

/// Switch an entry on or off. A system entry is switched off by the user's copy saying `Hidden=true`, as the
/// specification says; the system file is never touched.
pub fn autostart_enable(id: &str, on: bool) -> std::io::Result<()> {
    let id = safe_id(id)?;
    let own = autostart_dir().join(id);
    let text = match std::fs::read_to_string(&own) {
        Ok(t) => t,
        Err(_) => {
            let sys = config_dirs().into_iter().skip(1).map(|d| d.join("autostart").join(id)).find(|p| p.is_file());
            std::fs::read_to_string(sys.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such entry"))?)?
        }
    };
    let text = with_key(&with_key(&text, "Hidden", if on { "false" } else { "true" }), "X-GNOME-Autostart-enabled", if on { "true" } else { "false" });
    std::fs::create_dir_all(autostart_dir())?;
    crate::store::write_atomic(&own, &text).map_err(std::io::Error::other)
}

/// Start an installed application with the session: a copy of its desktop file. Returns the entry's id.
pub fn autostart_add_app(app_id: &str) -> std::io::Result<String> {
    let src = find(app_id).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such application"))?;
    let id = safe_id(app_id)?.to_string();
    let text = with_key(&with_key(&std::fs::read_to_string(src)?, "Hidden", "false"), "X-GNOME-Autostart-enabled", "true");
    std::fs::create_dir_all(autostart_dir())?;
    crate::store::write_atomic(&autostart_dir().join(&id), &text).map_err(std::io::Error::other)?;
    Ok(id)
}

/// Start a command with the session. Returns the entry's id (`kvarts-<program>[-n].desktop`).
pub fn autostart_add_command(command: &str) -> std::io::Result<String> {
    let command = command.trim();
    let prog = exec_program(command).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "empty command"))?;
    let slug: String = prog.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let dir = autostart_dir();
    std::fs::create_dir_all(&dir)?;
    let id = (1..)
        .map(|n| if n == 1 { format!("kvarts-{slug}.desktop") } else { format!("kvarts-{slug}-{n}.desktop") })
        .find(|id| !dir.join(id).exists())
        .unwrap_or_default();
    // the command as it was typed; a `%` would be read as a field code
    let exec = command.replace('%', "%%");
    let text = format!("[Desktop Entry]\nType=Application\nName={prog}\nExec={exec}\nX-Kvarts-Command=true\n");
    crate::store::write_atomic(&dir.join(&id), &text).map_err(std::io::Error::other)?;
    Ok(id)
}

/// Remove an entry of the user's own (a system entry is only switched off)
pub fn autostart_remove(id: &str) -> std::io::Result<()> {
    let id = safe_id(id)?;
    if config_dirs().into_iter().skip(1).any(|d| d.join("autostart").join(id).is_file()) {
        return autostart_enable(id, false);
    }
    std::fs::remove_file(autostart_dir().join(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_the_entry_group_only_and_localised() {
        let k = Keys::parse("[Desktop Entry]\nName=Files\nName[ru]=Файлы\nExec=dolphin %u\n[Desktop Action new]\nName=New window\n");
        assert_eq!(k.local("Name", "ru_RU.UTF-8"), Some("Файлы"));
        assert_eq!(k.local("Name", "de_DE.UTF-8"), Some("Files"));
        let e = Entry::from_text("[Desktop Entry]\nType=Application\nName=X\nExec=env A=1 /usr/bin/foo --bar %F\n", "x.desktop", Path::new("/x"), "en").unwrap();
        assert_eq!(e.program().as_deref(), Some("foo"));
        assert_eq!(e.command(), "env A=1 /usr/bin/foo --bar");
        assert!(Entry::from_text("[Desktop Entry]\nType=Link\nName=X\n", "x.desktop", Path::new("/x"), "en").is_none());
    }

    #[test]
    fn a_default_replaces_only_its_types() {
        let before = "[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\ntext/plain=a.desktop;\nimage/png=b.desktop;\n\n[Removed Associations]\n";
        let after = set_default_in(before, &["text/plain", "text/x-c"], "kate.desktop");
        assert_eq!(after, "[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\ntext/plain=kate.desktop;\nimage/png=b.desktop;\ntext/x-c=kate.desktop;\n\n[Removed Associations]\n");
        assert_eq!(set_default_in("", &["x/y"], "z.desktop"), "[Default Applications]\nx/y=z.desktop;\n");
        assert_eq!(group_ids(&after, "[Default Applications]", "image/png"), vec!["b.desktop"]);
    }

    #[test]
    fn switching_off_writes_hidden_into_the_entry_group() {
        let t = with_key("[Desktop Entry]\nName=A\nHidden=false\n[Desktop Action x]\nName=B\n", "Hidden", "true");
        assert_eq!(t, "[Desktop Entry]\nName=A\nHidden=true\n[Desktop Action x]\nName=B\n");
        assert_eq!(with_key("[Desktop Entry]\nName=A\n", "Hidden", "true"), "[Desktop Entry]\nName=A\nHidden=true\n");
        assert!(safe_id("../x.desktop").is_err() && safe_id("a.desktop").is_ok());
    }
}
