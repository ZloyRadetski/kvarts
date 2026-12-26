//! Which program asks, for the window to say. Everything comes from the process polkitd names and from files only root
//! can write; nothing from the text of the request, and not the name a process gives itself.
use std::{
    collections::HashMap,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

/// where the names and icons of installed programs are believed: the user's own folder is not one of them
const APPS: [&str; 2] = ["/usr/local/share/applications", "/usr/share/applications"];
/// one of these runs any script, so no single application is it
const RUNNERS: [&str; 11] = ["bash", "sh", "zsh", "fish", "python", "perl", "ruby", "node", "env", "flatpak", "electron"];

#[derive(Debug, Default, PartialEq)]
pub struct Program {
    /// "" = not known
    pub name: String,
    /// the file that runs, "" = not known
    pub path: String,
    /// a theme icon name or a path, "" = none
    pub icon: String,
    /// installed system-wide: the file is root's and is the one found at that path
    pub installed: bool,
}

/// polkitd puts both into the details itself, over anything a requester wrote there. `subject` is who the right is for,
/// `caller` who asked. An ordinary program may name another process of its user as the subject, so it is believed only
/// about itself; a system service (systemd, pkexec as root) is believed about the subject.
pub fn pid_of(details: &HashMap<String, String>) -> Option<u32> {
    let get = |k: &str| details.get(k).and_then(|v| v.parse::<u32>().ok()).filter(|p| *p > 1);
    let subject = get("polkit.subject-pid");
    let Some(caller) = details.get("polkit.caller-pid").and_then(|v| v.parse::<u32>().ok()) else { return subject };
    choose(subject, caller, euid(caller))
}

fn choose(subject: Option<u32>, caller: u32, caller_euid: Option<u32>) -> Option<u32> {
    match caller_euid {
        Some(u) if u < 1000 => subject,
        Some(_) => Some(caller),
        None => None, // gone already: nothing it said can be checked
    }
}

fn euid(pid: u32) -> Option<u32> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

/// read at once, when the request arrives: later the number may belong to another process
pub fn of(pid: u32) -> Program {
    let link = PathBuf::from(format!("/proc/{pid}/exe"));
    let Ok(target) = std::fs::read_link(&link) else { return Program::default() };
    // a replaced or removed file keeps its old path with a note
    let text = target.to_string_lossy();
    let path = PathBuf::from(text.strip_suffix(" (deleted)").unwrap_or(&text));
    // the same file, not only the same path: a process may live in a file system of its own, with its own /usr/bin
    let installed = match (std::fs::metadata(&link), std::fs::metadata(&path)) {
        (Ok(run), Ok(there)) => run.dev() == there.dev() && run.ino() == there.ino() && there.uid() == 0 && there.mode() & 0o022 == 0,
        _ => false,
    };
    let shown: String = path.to_string_lossy().chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    if !installed {
        // a name it chose itself could be anything: only the whole path says where it is
        return Program { name: shown.clone(), path: shown, icon: String::new(), installed };
    }
    let lang = std::env::var("LANG").unwrap_or_default();
    let (name, icon) = application(&APPS.map(Path::new), &path, &lang).unwrap_or((file, String::new()));
    Program { name, path: shown, icon, installed }
}

/// name and icon of the installed application that this file is
fn application(dirs: &[&Path], exe: &Path, lang: &str) -> Option<(String, String)> {
    let file = exe.file_name()?.to_str()?;
    if RUNNERS.iter().any(|r| file.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') == *r) {
        return None;
    }
    let short = lang.split(['_', '.']).next().unwrap_or("");
    let mut best = None;
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
        files.sort();
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            let keys: HashMap<&str, &str> = text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1)
                .take_while(|l| !l.starts_with('['))
                .filter_map(|l| l.split_once('='))
                .map(|(k, v)| (k.trim(), v.trim()))
                .collect();
            let mut exec = keys.get("Exec").copied().unwrap_or("").split_whitespace();
            let Some(first) = exec.next() else { continue };
            if keys.get("NoDisplay") == Some(&"true") || !runs(first.trim_matches('"'), exe) {
                continue;
            }
            let Some(name) = keys.get(format!("Name[{short}]").as_str()).or_else(|| keys.get("Name")) else { continue };
            let found = (name.to_string(), keys.get("Icon").copied().unwrap_or("").to_string());
            // the entry named after the file is the program; one that starts it with options is only a use of it
            if f.file_stem().is_some_and(|s| s.to_str() == Some(file)) {
                return Some(found);
            }
            if best.is_none() && exec.all(|a| a.starts_with('%')) {
                best = Some(found);
            }
        }
    }
    best
}

fn runs(command: &str, exe: &Path) -> bool {
    let found = if command.starts_with('/') {
        std::fs::canonicalize(command).ok()
    } else {
        ["/usr/local/bin", "/usr/bin"].iter().find_map(|d| std::fs::canonicalize(Path::new(d).join(command)).ok())
    };
    found.as_deref() == Some(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_subject_is_believed_from_a_system_service_only() {
        assert_eq!(choose(Some(50), 1, Some(0)), Some(50));
        assert_eq!(choose(Some(50), 60, Some(1000)), Some(60));
        assert_eq!(choose(Some(50), 60, None), None);
        assert_eq!(pid_of(&HashMap::new()), None);
    }

    /// a program of the user's own is shown by its path, an installed one by its name
    #[test]
    fn names_come_from_the_process() {
        let mine = of(std::process::id());
        // built by root (a container), the test itself counts as installed
        if euid(std::process::id()) != Some(0) {
            assert!(!mine.installed && mine.name.starts_with('/') && mine.icon.is_empty(), "{mine:?}");
        }
        let mut sleep = std::process::Command::new("/usr/bin/sleep").arg("5").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let p = of(sleep.id());
        let _ = sleep.kill();
        let _ = sleep.wait();
        assert!(p.installed && !p.name.is_empty() && p.path.starts_with('/'), "{p:?}");
        assert_eq!(of(u32::MAX - 1), Program::default());
    }

    #[test]
    fn applications_are_found_by_what_they_run() {
        let dir = std::env::temp_dir().join(format!("kvarts-authd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = std::fs::canonicalize("/usr/bin/sleep").unwrap();
        std::fs::write(dir.join("a.desktop"), "[Desktop Entry]\nName=With options\nExec=sleep --now\n").unwrap();
        assert_eq!(application(&[&dir], &exe, "ru_RU.UTF-8"), None);
        std::fs::write(dir.join("b.desktop"), "[Desktop Entry]\nName=Sleeper\nName[ru]=Соня\nIcon=bed\nExec=/usr/bin/sleep %U\n[Desktop Action x]\nName=No\n").unwrap();
        assert_eq!(application(&[&dir], &exe, "ru_RU.UTF-8"), Some(("Соня".into(), "bed".into())));
        assert_eq!(application(&[&dir], Path::new("/usr/bin/python3.14"), ""), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
