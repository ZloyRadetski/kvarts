//! What can be found: applications (.desktop files), the files of the home folder, the pages of Settings,
//! the launcher's own actions, and what was opened before.
use crate::{home, matching::norm};
use std::path::{Path, PathBuf};

/// the catalog configd wrote for the current language; English is the text itself
#[derive(Default, Clone)]
pub struct Lang {
    pub code: String,
    messages: serde_json::Value,
}

impl Lang {
    pub fn load() -> Lang {
        let text = std::fs::read_to_string(kvarts_ipc::runtime_dir().join("i18n.json")).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        Lang { code: v["lang"].as_str().unwrap_or("en").into(), messages: v["messages"].clone() }
    }
    pub fn tr(&self, s: &str) -> String {
        self.messages[s].as_str().unwrap_or(s).to_string()
    }
}

pub struct Entry {
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    pub detail: String,
    pub icon: String,
    /// normalised: the title first, then what else it is known as
    pub keys: Vec<String>,
}

fn tr(s: &str) -> &str {
    s // marks text for the translation catalogs; `Lang::tr` looks it up
}

/// words that find an application of a category, in English and in the user's language
fn synonyms(categories: &str) -> Vec<&'static str> {
    let mut v = vec![];
    for c in categories.split(';') {
        v.push(match c {
            "TerminalEmulator" => tr("terminal console command line"),
            "FileManager" => tr("files folders file manager explorer"),
            "WebBrowser" => tr("browser internet web"),
            "TextEditor" => tr("text editor notepad"),
            "Calculator" => tr("calculator"),
            "Settings" => tr("settings preferences options"),
            "Player" => tr("player music video"),
            "Viewer" => tr("viewer pictures photos"),
            "Archiving" => tr("archive zip"),
            _ => continue,
        });
    }
    v
}

/// developer / system helper tools pulled in as Qt or library dependencies that clutter an app launcher
const HIDDEN_APPS: &[&str] = &[
    "assistant", "designer", "linguist", "qdbusviewer",
    "assistant-qt6", "designer-qt6", "linguist-qt6", "qdbusviewer-qt6",
    "qt6ct", "qt5ct",
    "avahi-discover", "bssh", "bvnc",
    "lstopo", "qv4l2", "qvidcap",
    "org.gnupg.pinentry-qt", "org.gnupg.pinentry-qt5",
    "cmake-gui", "xdvi",
];

/// what an application is found by; `None` for one not shown in menus
fn app_entry(a: kvarts_config::desktop::Entry, lang: &Lang) -> Option<Entry> {
    if a.hidden || a.no_display || !a.for_this_desktop() || !a.installed() {
        return None;
    }
    let id = a.id.strip_suffix(".desktop").unwrap_or(&a.id).to_string();
    // let a user override in ~/.local/share/applications bring a hidden system tool back explicitly
    let user_override = a.path.starts_with(home().join(".local/share/applications"));
    if !user_override && HIDDEN_APPS.contains(&id.to_lowercase().as_str()) {
        return None;
    }
    let mut keys = vec![norm(&a.name)];
    // the English words as well as the user's language
    for k in ["Name", "GenericName", "Keywords"] {
        for v in [a.keys.get(k), a.keys.local(k, &lang.code)].into_iter().flatten() {
            keys.extend(v.split(';').map(norm));
        }
    }
    for s in synonyms(&a.categories.join(";")) {
        keys.push(norm(s));
        keys.push(norm(&lang.tr(s)));
    }
    keys.push(norm(&id));
    keys.push(norm(&a.program().unwrap_or_default()));
    keys.retain(|k| !k.is_empty());
    Some(Entry { kind: "app", id, name: a.name, detail: a.generic, icon: a.icon, keys })
}

/// one entry from its text, as `apps` reads it
#[cfg(test)]
fn desktop_entry(text: &str, id: String, lang: &Lang) -> Option<Entry> {
    let id = if id.ends_with(".desktop") { id } else { format!("{id}.desktop") };
    app_entry(kvarts_config::desktop::Entry::from_text(text, &id, Path::new("/x"), &lang.code)?, lang)
}

pub fn apps(lang: &Lang) -> Vec<Entry> {
    // the user's copy of an entry hides the system's, also when it says NoDisplay
    kvarts_config::desktop::applications(&lang.code).into_iter().filter_map(|a| app_entry(a, lang)).collect()
}

pub fn settings(lang: &Lang) -> Vec<Entry> {
    let mut out = vec![];
    let dir = home().join(".local/share/kvarts/settings.d");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(v) = std::fs::read_to_string(e.path()).unwrap_or_default().parse::<toml::Table>() else { continue };
        let Some(page) = v.get("page") else { continue };
        let s = |k: &str| page.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        let (id, title) = (s("id"), s("title"));
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let local = lang.tr(&title);
        let keys = vec![norm(&local), norm(&title), norm(&id), norm(&lang.tr(&s("subtitle")))];
        out.push(Entry { kind: "setting", id, name: local, detail: lang.tr(tr("Settings")), icon: "preferences-system".into(), keys });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn actions(lang: &Lang) -> Vec<Entry> {
    [
        ("power", tr("Power"), tr("power off shut down sleep restart timer"), "system-shutdown"),
        ("sleep", tr("Sleep"), tr("sleep suspend"), "system-suspend"),
        ("reboot", tr("Restart"), tr("restart reboot"), "system-reboot"),
        ("poweroff", tr("Shut down"), tr("shut down power off"), "system-shutdown"),
        ("timer", tr("Shutdown timer"), tr("timer shut down later"), "chronometer"),
        ("fortnite", tr("Fortnite"), tr("fortnite game easy anti-cheat eac"), "applications-games"),
        ("lock", tr("Lock screen"), tr("lock screen"), "system-lock-screen"),
        ("logout", tr("Log out"), tr("log out sign out"), "system-log-out"),
        ("picture", tr("Next launcher picture"), tr("picture wallpaper image change"), "image-x-generic"),
    ]
    .into_iter()
    .map(|(id, title, words, icon)| {
        let keys = [lang.tr(title), title.to_string(), words.to_string(), lang.tr(words)].iter().map(|s| norm(s)).collect();
        Entry { kind: "action", id: id.into(), name: lang.tr(title), detail: lang.tr(tr("System")), icon: icon.into(), keys }
    })
    .collect()
}

// ---- files ----------------------------------------------------------------

const MAX_FILES: usize = 150_000;
/// build output and package caches: thousands of files nobody looks for
const SKIP: [&str; 4] = ["node_modules", "target", "__pycache__", "venv"];

pub struct File {
    pub path: String,
    pub dir: bool,
    pub modified: u64,
}

impl File {
    /// the last part of the path (not stored: 150 000 files would each carry a second copy)
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }
    pub fn is_image(&self) -> bool {
        !self.dir && is_image(self.name())
    }
    pub fn entry(&self) -> Entry {
        let home = home().to_string_lossy().to_string();
        let parent = Path::new(&self.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let parent = parent.strip_prefix(&home).map(|r| format!("~{r}")).unwrap_or(parent);
        let (kind, icon) = if self.dir { ("folder", "folder") } else if is_image(self.name()) { ("image", "image-x-generic") } else { ("file", "text-x-generic") };
        Entry { kind, id: self.path.clone(), name: self.name().into(), detail: parent, icon: icon.into(), keys: vec![] }
    }
}

fn is_image(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    ["png", "jpg", "jpeg", "webp", "gif", "svg", "avif", "jxl", "bmp", "heic"].contains(&ext.as_str())
}

fn file(p: &Path, dir: bool) -> Option<File> {
    let modified = p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    p.file_name()?;
    Some(File { path: p.to_str()?.into(), dir, modified })
}

/// breadth first, so that the limit cuts the deepest files; hidden folders and links are left out
pub fn files(root: &Path) -> Vec<File> {
    let mut out = vec![];
    let mut queue = std::collections::VecDeque::from([root.to_path_buf()]);
    while let Some(d) = queue.pop_front() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(t) = e.file_type() else { continue };
            if name.starts_with('.') || t.is_symlink() || (t.is_dir() && SKIP.contains(&name.as_str())) {
                continue;
            }
            if let Some(f) = file(&e.path(), t.is_dir()) {
                out.push(f);
            }
            if t.is_dir() {
                queue.push_back(e.path());
            }
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out
}

/// what applications recorded as recently opened (the freedesktop list), newest first
pub fn recent() -> Vec<File> {
    let text = std::fs::read_to_string(home().join(".local/share/recently-used.xbel")).unwrap_or_default();
    let mut found: Vec<(String, String)> = text
        .split("<bookmark ")
        .skip(1)
        .filter_map(|b| {
            let attr = |n: &str| b.split_once(&format!("{n}=\"")).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| v.to_string());
            Some((attr("modified").unwrap_or_default(), attr("href")?))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
        .into_iter()
        .filter_map(|(_, href)| {
            let p = PathBuf::from(unescape(href.strip_prefix("file://")?));
            file(&p, p.is_dir())
        })
        .collect()
}

fn unescape(s: &str) -> String {
    let s = s.replace("&apos;", "'").replace("&amp;", "&");
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_entry_is_found_by_its_category() {
        let t = "[Desktop Entry]\nType=Application\nName=Alacritty\nGenericName=Terminal\nExec=/usr/bin/alacritty -e x\nCategories=System;TerminalEmulator;\n[Desktop Action New]\nName=New Terminal\n";
        let e = desktop_entry(t, "Alacritty".into(), &Lang::default()).unwrap();
        assert_eq!((e.name.as_str(), e.detail.as_str()), ("Alacritty", "Terminal"));
        assert!(e.keys.iter().any(|k| k.contains("console")));
        assert!(desktop_entry("[Desktop Entry]\nType=Application\nName=x\nNoDisplay=true\n", "x".into(), &Lang::default()).is_none());
    }

    #[test]
    fn escaped_paths() {
        assert_eq!(unescape("/a%20b/%D1%84.txt"), "/a b/ф.txt");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn de(text: &str) -> Option<Entry> {
        desktop_entry(text, "id".into(), &Lang::default())
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-searchd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn hidden_and_non_application_entries_are_skipped() {
        assert!(de("[Desktop Entry]\nType=Application\nName=x\nHidden=true\n").is_none());
        assert!(de("[Desktop Entry]\nType=Link\nName=x\n").is_none());
        assert!(de("[Desktop Entry]\nType=Application\n").is_none(), "no name");
        assert!(de("").is_none());
        assert!(de("[Desktop Entry]\nType=Application\nName=Gnome Tool\nOnlyShowIn=GNOME;\n").is_none());
        for junk in ["designer", "assistant", "linguist", "qdbusviewer", "qt6ct", "avahi-discover", "lstopo"] {
            let e = desktop_entry("[Desktop Entry]\nType=Application\nName=Tool\n", junk.into(), &Lang::default());
            assert!(e.is_none(), "{junk} should be hidden from the launcher");
        }
    }

    #[test]
    fn only_the_main_group_counts() {
        let e = de("[Desktop Action X]\nName=Wrong\n[Desktop Entry]\nType=Application\nName=Right\n[Other]\nName=Bad\n").unwrap();
        assert_eq!(e.name, "Right");
    }

    #[test]
    fn keys_start_with_the_title_and_include_keywords_id_and_binary() {
        let e = de("[Desktop Entry]\nType=Application\nName=Foo Bar\nKeywords=Alpha;Beta;\nExec=/opt/x/foobin --flag %U\nIcon=foo\n").unwrap();
        assert_eq!(e.keys[0], "foo bar");
        for k in ["alpha", "beta", "id", "foobin"] {
            assert!(e.keys.iter().any(|x| x == k), "{k}");
        }
        assert_eq!(e.icon, "foo");
        assert_eq!(e.kind, "app");
        assert!(e.keys.iter().all(|k| !k.is_empty()));
    }

    #[test]
    fn localized_name_wins_when_the_language_matches() {
        let lang = Lang { code: "ru_RU".into(), ..Lang::default() };
        let t = "[Desktop Entry]\nType=Application\nName=Calculator\nName[ru]=Калькулятор\n";
        let e = desktop_entry(t, "c".into(), &lang).unwrap();
        assert_eq!(e.name, "Калькулятор");
        assert!(e.keys.iter().any(|k| k == "calculator"), "the English name still finds it");
    }

    #[test]
    fn synonyms_of_known_categories_only() {
        assert!(synonyms("Utility;TerminalEmulator;").iter().any(|s| s.contains("terminal")));
        assert!(synonyms("Unknown;Nothing").is_empty());
        assert_eq!(synonyms("").len(), 0);
        assert_eq!(synonyms("Settings;Player").len(), 2);
    }

    #[test]
    fn image_extensions() {
        assert!(is_image("a.PNG"));
        assert!(is_image("x.tar.jpg"));
        assert!(is_image("p.heic"));
        assert!(!is_image("a.txt"));
        assert!(!is_image(""));
    }

    #[test]
    fn file_kind_icon_and_name() {
        let f = |name: &str, dir| File { path: format!("/srv/{name}"), dir, modified: 0 };
        assert_eq!(f("a.png", false).entry().kind, "image");
        assert_eq!(f("a.txt", false).entry().kind, "file");
        assert_eq!(f("a.png", true).entry().kind, "folder");
        assert!(!f("a.png", true).is_image());
        assert!(f("a.png", false).is_image());
        let e = f("a.txt", false).entry();
        assert_eq!((e.name.as_str(), e.detail.as_str(), e.id.as_str()), ("a.txt", "/srv", "/srv/a.txt"));
    }

    #[test]
    fn unescape_variants() {
        assert_eq!(unescape("a&amp;b"), "a&b");
        assert_eq!(unescape("it&apos;s"), "it's");
        assert_eq!(unescape("100%"), "100%");
        assert_eq!(unescape("%zz"), "%zz");
        assert_eq!(unescape("%"), "%");
        assert_eq!(unescape(""), "");
        assert_eq!(unescape("%2Fx"), "/x");
    }

    #[test]
    fn files_walks_breadth_first_and_skips_hidden_links_and_junk() {
        let root = tmp("walk");
        std::fs::create_dir_all(root.join("sub/deep")).unwrap();
        std::fs::create_dir_all(root.join(".hid")).unwrap();
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        for f in ["top.txt", "sub/mid.txt", "sub/deep/low.txt", ".hid/x", ".dot", "node_modules/y", "target/z"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        std::os::unix::fs::symlink(root.join("top.txt"), root.join("link")).unwrap();
        let out = files(&root);
        let names: Vec<&str> = out.iter().map(|f| f.name()).collect();
        for n in ["top.txt", "sub", "mid.txt", "deep", "low.txt"] {
            assert!(names.contains(&n), "{n} in {names:?}");
        }
        for n in [".hid", ".dot", "x", "link", "node_modules", "target", "y", "z"] {
            assert!(!names.contains(&n), "{n} in {names:?}");
        }
        let pos = |n: &str| names.iter().position(|x| *x == n).unwrap();
        assert!(pos("top.txt") < pos("low.txt"), "shallow files come before deep ones");
        assert!(out.iter().find(|f| f.name() == "sub").unwrap().dir);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_of_a_missing_dir_is_empty() {
        assert!(files(Path::new("/nonexistent/kvarts-test")).is_empty());
    }

    #[test]
    fn data_dirs_follow_the_environment() {
        // only reads; the variables are not changed
        let d = kvarts_config::desktop::data_dirs();
        assert!(!d.is_empty());
    }
}
