//! Package manifest (`kvarts.toml`): who the package is, which slot it fills, which Kvarts API it was
//! written for and what it needs. The old `meta.toml` is still read, as a manifest with `api = 0`
//! (shown in the gallery as too old to run).
//!
//! ```toml
//! id = "my-panel"            # defaults to the folder name
//! version = "1.2.0"
//! api = 1                    # Kvarts API the package was written for
//! slot = "panel"             # must match the kind of folder it is installed into
//! name = { en = "My panel", ru = "Моя панель" }
//! description = { en = "…", ru = "…" }
//! author = "you"
//! source = "https://…"       # where updates come from; empty = installed from a file
//! permissions = ["windows.control"]
//! requires = ["other-package"]
//! order = 10                 # gallery position of built-ins
//! icon = "input-keyboard"    # a panel part's sign in the panel's editor
//! ```
//! Any other table (a decoration's `[frame]`, …) belongs to the slot and is kept in `extra`.
use crate::Text;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const FILE: &str = "kvarts.toml";
pub const LEGACY_FILE: &str = "meta.toml";

/// The Kvarts API version this build provides.
pub const API: u32 = 1;
/// The oldest API this build still runs. A legacy `meta.toml` package is API 0: it imported the
/// shell's own `qs.services` / `qs.modules`, which became `import Kvarts 1.0` in API 1, so it no
/// longer runs and the built-in package of its slot is used instead.
pub const MIN_API: u32 = 1;

/// Permissions a package may ask for (docs/ARCHITECTURE.md §6).
pub const PERMISSIONS: [&str; 19] = [
    "windows.read",
    "windows.control",
    "shortcuts.read",
    "notifications.read",
    "media",
    "audio",
    "audio.listen",
    "power",
    "network",
    "bluetooth",
    "session",
    "idle.inhibit",
    "files.home",
    "clipboard",
    "shelf",
    "recording",
    "privacy",
    "exec",
    "net.internet",
];

/// High-risk permissions that can access sensitive user data, run commands, record the screen, or reach the network.
pub const DANGEROUS_PERMISSIONS: [&str; 8] = [
    "exec",
    "files.home",
    "clipboard",
    "recording",
    "notifications.read",
    "privacy",
    "network",
    "net.internet",
];

pub fn is_dangerous(p: &str) -> bool {
    DANGEROUS_PERMISSIONS.contains(&p)
}

pub fn dangerous_in(permissions: &[String]) -> Vec<String> {
    permissions.iter().filter(|p| is_dangerous(p)).cloned().collect()
}

pub fn has_dangerous(permissions: &[String]) -> bool {
    permissions.iter().any(|p| is_dangerous(p))
}

/// Human-readable summary of all permissions a package requests (always non-empty for code packages).
pub fn permissions_summary(permissions: &[String], lang: &str) -> String {
    use crate::i18n::{catalog, fill, tr_noop};
    let t = catalog(lang);
    if permissions.is_empty() {
        t.tr(tr_noop("No extra permissions"))
    } else {
        fill(&t.tr(tr_noop("Permissions: {list}")), &[("list", &permission_list(permissions, lang))])
    }
}

/// Warning line if any permission is high-risk; empty string otherwise.
pub fn dangerous_warning(permissions: &[String], lang: &str) -> String {
    use crate::i18n::{catalog, fill, tr_noop};
    let danger = dangerous_in(permissions);
    if danger.is_empty() {
        return String::new();
    }
    let t = catalog(lang);
    fill(&t.tr(tr_noop("⚠ Dangerous permissions: {list}")), &[("list", &permission_list(&danger, lang))])
}

/// Warning banner text for an install consent batch (`NeedsConsent`) when any package requests dangerous permissions.
pub fn consent_danger_text(asking: &[(String, Vec<String>)], lang: &str) -> String {
    use crate::i18n::{catalog, fill, tr_noop};
    let mut found: Vec<String> = vec![];
    for (_, perms) in asking {
        for p in dangerous_in(perms) {
            if !found.contains(&p) {
                found.push(p);
            }
        }
    }
    if found.is_empty() {
        return String::new();
    }
    let t = catalog(lang);
    fill(&t.tr(tr_noop("⚠ Dangerous permissions: {list}")), &[("list", &permission_list(&found, lang))])
}

/// what a permission opens, in words for the person installing a package (English; translate to show)
pub fn permission_label(p: &str) -> &str {
    use crate::i18n::tr_noop;
    match p {
        "windows.read" => tr_noop("see the open windows"),
        "windows.control" => tr_noop("switch, close and kill windows"),
        "shortcuts.read" => tr_noop("see your keyboard shortcuts and the commands they run"),
        "notifications.read" => tr_noop("read your notifications"),
        "media" => tr_noop("control media players"),
        "audio" => tr_noop("change the volume and audio devices"),
        "audio.listen" => tr_noop("hear the spectrum of what the system plays"),
        "power" => tr_noop("see the battery and choose the power profile"),
        "network" => tr_noop("see and change network connections and the proxy"),
        "bluetooth" => tr_noop("see and pair Bluetooth devices"),
        "session" => tr_noop("sleep, restart, shut down and log out"),
        "idle.inhibit" => tr_noop("keep the computer from sleeping"),
        "files.home" => tr_noop("full access: your files"),
        "clipboard" => tr_noop("read and change your clipboard history"),
        "shelf" => tr_noop("see what is on the shelf, put things there and open them"),
        "recording" => tr_noop("record the screen and the microphone"),
        "privacy" => tr_noop("see which programs watch your screen, listen to the microphone or use the camera, and stop screen sharing"),
        "exec" => tr_noop("full access: run any program"),
        "net.internet" => tr_noop("use the internet"),
        other => other,
    }
}

/// the permissions as one line in `lang`
pub fn permission_list(permissions: &[String], lang: &str) -> String {
    let t = crate::i18n::catalog(lang);
    permissions.iter().map(|p| t.tr(permission_label(p))).collect::<Vec<_>>().join(", ")
}

/// the lines of the question before installing: one package on each, with what it asks for
pub fn consent_text(asking: &[(String, Vec<String>)], lang: &str) -> String {
    let nothing = crate::i18n::catalog(lang).tr(crate::i18n::tr_noop("runs its own code, asks for nothing more"));
    let line = |(name, p): &(String, Vec<String>)| format!("{name}: {}", if p.is_empty() { nothing.to_string() } else { permission_list(p, lang) });
    asking.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Package folder kind → the slot its packages fill.
pub fn slot_of_kind(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "decorations" => "decoration",
        "panels" => "panel",
        "panel-parts" => "panel-part",
        "widgets" => "widget",
        "notifications" => "notifications",
        "launchers" => "launcher",
        "osd" => "osd",
        "polkit" => "polkit",
        "session-menu" => "session-menu",
        "clipboard" => "clipboard",
        "shelves" => "shelf",
        "animations" => "animation",
        "boot-splash" => "boot-splash",
        "greeter" => "greeter",
        "color-pickers" => "color-picker",
        "file-pickers" => "file-picker",
        "look-switchers" => "looks",
        "switchers" => "switcher",
        "lockscreen" => "lockscreen",
        "snap" => "snap",
        "overview" => "overview",
        "recorder" => "recorder",
        "shortcuts" => "shortcuts",
        "weather" => "weather",
        "extensions" => "extension",
        _ => return None,
    })
}

/// Why a package cannot run.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// the manifest does not parse
    Broken(String),
    /// written for a newer Kvarts API
    TooNew(u32),
    /// written for an API this Kvarts no longer runs
    TooOld(u32),
    /// fills another slot (its slot, the folder's slot)
    WrongSlot(String, &'static str),
}

impl Problem {
    pub fn text(&self, lang: &str) -> String {
        use crate::i18n::fill;
        let t = crate::i18n::catalog(lang);
        match self {
            Problem::Broken(e) => fill(&t.tr("broken manifest: {error}"), &[("error", e)]),
            Problem::TooNew(a) => fill(&t.tr("needs a newer Kvarts (package API {api}, this Kvarts has {have})"), &[("api", a), ("have", &API)]),
            Problem::TooOld(a) => fill(&t.tr("written for an old Kvarts (package API {api}, oldest supported {min})"), &[("api", a), ("min", &MIN_API)]),
            Problem::WrongSlot(has, want) => fill(&t.tr("is a \"{has}\" package, not \"{want}\""), &[("has", has), ("want", want)]),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text("en"))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version: String,
    /// `None` in the file: 0 for a legacy `meta.toml`, else the current API
    pub api: Option<u32>,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub name: Text,
    pub description: Option<Text>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    pub order: Option<i64>,
    /// the package of the same kind whose settings this one uses (`settings_from = "kvarts"`): a panel with another
    /// look on the same shared part keeps the user's choices and does not repeat their description
    pub settings_from: Option<String>,
    /// a panel that repaints what lies on it when its glass turns light (`GlassTone`); the glass of any other stays dark
    #[serde(default)]
    pub turns_light: bool,
    /// an extension that needs GPU/GL rendering (ShaderEffect); false (default) runs on software rendering
    #[serde(default)]
    pub gpu: bool,
    /// an icon name for lists of packages (the panel's editor); a glyph of `Icon` or one of the icon theme
    pub icon: Option<String>,
    /// tables and keys the slot defines itself (`[frame]` of a decoration, …)
    #[serde(flatten)]
    pub extra: toml::Table,
    /// read from `meta.toml`
    #[serde(skip)]
    pub legacy: bool,
    /// the manifest could not be parsed
    #[serde(skip)]
    pub error: Option<String>,
    /// `id` was not in the file and is the folder name
    #[serde(skip)]
    pub id_from_folder: bool,
}

/// what in QML needs which permission: a package that uses the left one has to declare the right one
pub const USES: [(&str, &str); 29] = [
    ("Windows.", "windows.read"),
    ("Windows.close(", "windows.control"),
    ("Workspaces.", "windows.read"),
    ("Workspaces.switchTo(", "windows.control"),
    ("Workspaces.next(", "windows.control"),
    ("Workspaces.previous(", "windows.control"),
    ("Workspaces.moveWindow(", "windows.control"),
    ("AppMenu.", "windows.read"),
    ("AppMenu.trigger(", "windows.control"),
    ("TaskMenu", "windows.control"),
    ("Taskbar {", "windows.control"),
    ("Launcher {", "session"),
    ("Launcher {", "files.home"),
    ("Windows.hide", "privacy"),
    ("hideable: true", "privacy"),
    ("Session.", "session"),
    ("Session.stayAwake", "idle.inhibit"),
    ("Session.setStayAwake", "idle.inhibit"),
    ("KeepAwake", "idle.inhibit"),
    ("Search.", "files.home"),
    ("Shortcuts.", "shortcuts.read"),
    ("Notifications.", "notifications.read"),
    ("Network.", "network"),
    ("Network.fetch(", "net.internet"),
    ("Bluetooth.", "bluetooth"),
    ("Media.", "media"),
    ("Capture.", "recording"),
    ("Privacy.", "privacy"),
    ("Spectrum.", "audio.listen"),
];

/// forbidden direct system calls in package QML (packages talk to the system only through `import Kvarts`)
pub const FORBIDDEN_QML: [&str; 10] = [
    "Process {",
    "execDetached",
    "Socket {",
    "busctl",
    "qdbus",
    "kreadconfig",
    "kwriteconfig",
    "org.kde.",
    "import Quickshell.Services",
    "import Quickshell.Io",
];

/// forbidden calls found in QML files of `dir`: (file, line_number_from_1, match)
pub fn forbidden_qml(dir: &Path) -> Vec<(PathBuf, usize, &'static str)> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&cur) else { continue };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "qml") {
                for (n, l) in std::fs::read_to_string(&p).unwrap_or_default().lines().enumerate() {
                    if l.trim_start().starts_with("//") {
                        continue;
                    }
                    for w in FORBIDDEN_QML {
                        if l.contains(w) {
                            out.push((p.clone(), n + 1, w));
                        }
                    }
                }
            }
        }
    }
    out
}

/// permissions the QML of a package folder uses but `declared` lacks: (file, what is used, permission)
pub fn undeclared(dir: &Path, declared: &[String]) -> Vec<(PathBuf, &'static str, &'static str)> {
    let mut out = vec![];
    let Ok(files) = std::fs::read_dir(dir) else { return out };
    let mut files: Vec<PathBuf> = files.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "qml")).collect();
    files.sort();
    for qml in files {
        let code: String = std::fs::read_to_string(&qml).unwrap_or_default().lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
        // the keep-awake switch is on `Session`, and HTTP fetch is on `Network`: neither requires the broader right
        let session = code.replace("Session.stayAwake", "").replace("Session.setStayAwake", "");
        let network = code.replace("Network.fetch(", "");
        for (what, permission) in USES {
            let code = if what == "Session." {
                &session
            } else if what == "Network." {
                &network
            } else {
                &code
            };
            if code.contains(what) && !declared.iter().any(|p| p == permission) {
                out.push((qml.clone(), what, permission));
            }
        }
    }
    out
}

/// the manifest file of a package folder: `kvarts.toml`, else a legacy `meta.toml`
pub fn file_in(dir: &Path) -> Option<PathBuf> {
    [FILE, LEGACY_FILE].iter().map(|f| dir.join(f)).find(|p| p.is_file())
}

/// is this folder a Kvarts package (has a manifest)?
pub fn is_package(dir: &Path) -> bool {
    file_in(dir).is_some()
}

impl Manifest {
    /// Parse a manifest text. `legacy` = it came from `meta.toml`.
    pub fn parse(text: &str, legacy: bool) -> Result<Manifest, toml::de::Error> {
        let mut m: Manifest = toml::from_str(text)?;
        m.legacy = legacy;
        Ok(m)
    }

    /// Read the manifest of a package folder; the id defaults to the folder name.
    /// A folder without a manifest gives `None`; a broken one gives an empty manifest with `error`
    /// set, so the gallery can still show and remove it.
    pub fn read(dir: &Path) -> Option<Manifest> {
        let file = file_in(dir)?;
        let legacy = file.file_name().is_some_and(|n| n == LEGACY_FILE);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut m = Manifest::parse(&text, legacy)
            .unwrap_or_else(|e| Manifest { legacy, error: Some(format!("{}: {e}", file.display())), ..Default::default() });
        if m.id.is_empty() {
            m.id = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
            m.id_from_folder = true;
        }
        Some(m)
    }

    /// API version the package was written for
    pub fn api(&self) -> u32 {
        self.api.unwrap_or(if self.legacy { 0 } else { API })
    }

    /// Why this package cannot run in a folder of `kind`, or `None` when it can.
    pub fn problem(&self, kind: &str) -> Option<Problem> {
        if let Some(e) = &self.error {
            return Some(Problem::Broken(e.clone()));
        }
        let api = self.api();
        if api > API {
            return Some(Problem::TooNew(api));
        }
        if api < MIN_API {
            return Some(Problem::TooOld(api));
        }
        match slot_of_kind(kind) {
            Some(want) if !self.slot.is_empty() && self.slot != want => Some(Problem::WrongSlot(self.slot.clone(), want)),
            Some("weather") => crate::weather::check(&self.extra).err().map(Problem::Broken),
            _ => None,
        }
    }

    /// requested permissions that this Kvarts does not know (shown, never granted)
    pub fn unknown_permissions(&self) -> Vec<String> {
        self.permissions.iter().filter(|p| !PERMISSIONS.contains(&p.as_str())).cloned().collect()
    }

    /// is `id` safe as a folder name?
    pub fn valid_id(id: &str) -> bool {
        !id.is_empty() && id != "." && id != ".." && !id.contains('/') && !id.contains('\\')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_manifest() {
        let m = Manifest::parse(
            r#"
id = "bar"
version = "1.0.0"
api = 1
slot = "panel"
name = { en = "Bar", ru = "Бар" }
permissions = ["windows.control", "teleport"]
[frame]
title_h = 30
"#,
            false,
        )
        .unwrap();
        assert_eq!(m.api(), 1);
        assert_eq!(m.problem("panels"), None);
        assert_eq!(m.name.get("ru"), "Бар");
        assert_eq!(m.unknown_permissions(), vec!["teleport".to_string()]);
        assert_eq!(m.extra["frame"]["title_h"].as_integer(), Some(30));
    }

    #[test]
    fn legacy_is_api_0_and_too_old() {
        let m = Manifest::parse("name = \"Old\"\norder = 5\n", true).unwrap();
        assert_eq!(m.api(), 0);
        assert_eq!(m.order, Some(5));
        assert_eq!(m.problem("panels"), Some(Problem::TooOld(0)));
    }

    #[test]
    fn incompatible() {
        let newer = Manifest::parse(&format!("api = {}\n", API + 1), false).unwrap();
        assert_eq!(newer.problem("panels"), Some(Problem::TooNew(API + 1)));
        let wrong_slot = Manifest::parse("slot = \"launcher\"\n", false).unwrap();
        assert_eq!(wrong_slot.problem("panels"), Some(Problem::WrongSlot("launcher".into(), "panel")));
        assert!(wrong_slot.problem("launchers").is_none());
        assert!(Manifest::parse("api = \"one\"\n", false).is_err());
        // a manifest without api is written for this Kvarts
        assert_eq!(Manifest::parse("", false).unwrap().api(), API);
    }

    /// every built-in package in the repo has a current manifest that runs in its folder
    #[test]
    fn builtin_packages_run() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let mut n = 0;
        for kind in crate::packages::SHELL_KINDS {
            for e in std::fs::read_dir(root.join(kind)).unwrap().flatten().filter(|e| e.path().is_dir()) {
                let m = Manifest::read(&e.path()).unwrap_or_else(|| panic!("{} has no manifest", e.path().display()));
                assert!(!m.legacy, "{}: still meta.toml", e.path().display());
                assert!(!m.id_from_folder && m.id == e.file_name().to_string_lossy(), "{}: id", e.path().display());
                assert_eq!(m.api, Some(API), "{}", e.path().display());
                assert_eq!(Some(m.slot.as_str()), slot_of_kind(kind), "{}", e.path().display());
                assert_eq!(m.problem(kind), None, "{}", e.path().display());
                assert!(m.unknown_permissions().is_empty(), "{}", e.path().display());
                n += 1;
            }
        }
        assert!(n >= 20, "only {n} built-in packages found");
    }

    #[test]
    fn ids() {
        assert!(Manifest::valid_id("my-panel"));
        assert!(!Manifest::valid_id("../x"));
        assert!(!Manifest::valid_id(""));
    }

    #[test]
    fn dangerous_permissions_are_flagged_and_summarised() {
        assert!(!has_dangerous(&[]));
        assert!(!has_dangerous(&["media".into(), "audio".into()]));
        assert!(has_dangerous(&["media".into(), "files.home".into()]));
        assert_eq!(dangerous_in(&["audio".into(), "exec".into(), "clipboard".into()]), vec!["exec", "clipboard"]);
        assert_eq!(permissions_summary(&[], "en"), "No extra permissions");
        assert!(permissions_summary(&["media".into()], "en").starts_with("Permissions: "));
        assert_eq!(dangerous_warning(&["media".into()], "en"), "");
        assert!(dangerous_warning(&["exec".into()], "en").contains("Dangerous permissions"));
        assert!(consent_danger_text(&[("X".into(), vec!["clipboard".into()])], "en").contains("clipboard"));
        assert_eq!(consent_danger_text(&[("X".into(), vec!["media".into()])], "en"), "");
    }

    /// a built-in package that starts using a part of the API has to declare it, or the daemons refuse it
    #[test]
    fn builtin_packages_declare_what_they_use() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        for kind in ["panels", "panel-parts", "widgets", "extensions", "launchers", "notifications", "osd", "polkit", "session-menu", "clipboard", "shelves", "color-pickers", "file-pickers", "look-switchers", "switchers", "lockscreen", "snap", "overview", "recorder", "shortcuts"] {
            let Ok(rd) = std::fs::read_dir(root.join(kind)) else { continue };
            for dir in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                let m = Manifest::read(&dir).unwrap();
                let missing = undeclared(&dir, &m.permissions);
                assert!(missing.is_empty(), "undeclared permissions: {missing:?}");
            }
        }
    }
}
