//! What was borrowed, on disk: given back over D-Bus while KWin runs, and by editing `kglobalshortcutsrc`
//! after it is gone (end of the session).

use crate::{accel::Accel, Action};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    component: String,
    action: String,
    keys: Vec<i32>,
    /// the line of the file as it was, `None` if there was none
    line: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    entries: Vec<Entry>,
}

fn path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("kvarts/shortcuts-saved.json")
}

/// the `--group` arguments of a component: shortcuts of programs live in `[services][name.desktop]`
fn groups(component: &str) -> Vec<&str> {
    match component.ends_with(".desktop") {
        true => vec!["--group", "services", "--group", component],
        false => vec!["--group", component],
    }
}

fn read_line(component: &str, action: &str) -> Option<String> {
    const NONE: &str = "\u{1}none";
    let out = Command::new("kreadconfig6").args(["--file", "kglobalshortcutsrc"]).args(groups(component)).args(["--key", action, "--default", NONE]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
    (out.status.success() && s != NONE).then_some(s)
}

fn write_line(component: &str, action: &str, line: Option<&str>) {
    let mut c = Command::new("kwriteconfig6");
    c.args(["--file", "kglobalshortcutsrc"]).args(groups(component)).args(["--key", action]);
    match line {
        Some(l) => c.arg("--").arg(l),
        None => c.arg("--delete"),
    };
    let _ = c.status();
}

impl Saved {
    pub fn load() -> Saved {
        std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn store(&self) -> Result<()> {
        let p = path();
        if self.entries.is_empty() {
            let _ = std::fs::remove_file(p);
            return Ok(());
        }
        std::fs::create_dir_all(p.parent().unwrap())?;
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }

    /// Keep the state of `a` from before its first change; written at once, so a crash cannot lose it.
    /// The entry stays until the session ends: KWin writes the file some time after a change, so reading it
    /// again after giving the keys back could still show our own value.
    pub(crate) fn remember(&mut self, bus: &Accel, a: &Action) -> Result<()> {
        if self.entries.iter().any(|e| e.component == a.component && e.action == a.name) {
            return Ok(());
        }
        let line = read_line(&a.component, &a.name);
        self.entries.push(Entry { component: a.component.clone(), action: a.name.clone(), keys: bus.keys(a)?, line });
        self.store()
    }

    pub(crate) fn give_back(&mut self, bus: &Accel) -> Result<()> {
        for e in &self.entries {
            bus.set(&Action::new(&e.component, &e.action), &e.keys)?;
        }
        Ok(())
    }
}

/// the keys an action had before Kvarts touched it
pub fn original(a: &Action) -> Option<Vec<i32>> {
    Saved::load().entries.into_iter().find(|e| e.component == a.component && e.action == a.name).map(|e| e.keys)
}

/// After KWin has exited: put the borrowed lines back into the file and remove Kvarts' own actions, so that
/// their keys do not look taken in Plasma. `own` = the names registered under our component.
pub fn restore_file() -> Result<()> {
    let mut saved = Saved::load();
    for e in &saved.entries {
        write_line(&e.component, &e.action, e.line.as_deref());
    }
    saved.entries.clear();
    saved.store()?;
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    let file = config.join("kglobalshortcutsrc");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut ours = false;
    for l in text.lines() {
        if l.starts_with('[') {
            ours = l == format!("[{}]", crate::OWN);
        } else if let Some((name, _)) = l.split_once('=').filter(|_| ours) {
            write_line(crate::OWN, name, None);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // path() reads the environment: tests that set it must not overlap
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_state<R>(f: impl FnOnce(&std::path::Path) -> R) -> R {
        let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("kvarts-keys-state-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let old = std::env::var_os("XDG_STATE_HOME");
        unsafe { std::env::set_var("XDG_STATE_HOME", &dir) };
        let r = f(&dir);
        match old { Some(o) => unsafe { std::env::set_var("XDG_STATE_HOME", o) }, None => unsafe { std::env::remove_var("XDG_STATE_HOME") } }
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    fn entry(c: &str, a: &str, keys: Vec<i32>) -> Entry { Entry { component: c.into(), action: a.into(), keys, line: Some("x,y,z".into()) } }

    #[test]
    fn groups_for_desktop_services_and_plain_components() {
        assert_eq!(groups("kwin"), ["--group", "kwin"]);
        assert_eq!(groups("org.kde.dolphin.desktop"), ["--group", "services", "--group", "org.kde.dolphin.desktop"]);
        assert_eq!(groups(""), ["--group", ""]);
        // only a trailing ".desktop" counts
        assert_eq!(groups("a.desktop.b"), ["--group", "a.desktop.b"]);
    }

    #[test]
    fn path_follows_xdg_state_home() {
        with_state(|d| assert_eq!(path(), d.join("kvarts/shortcuts-saved.json")));
    }

    #[test]
    fn load_without_file_is_empty() {
        with_state(|_| assert!(Saved::load().entries.is_empty()));
    }

    #[test]
    fn load_corrupt_file_is_empty() {
        with_state(|_| {
            std::fs::create_dir_all(path().parent().unwrap()).unwrap();
            std::fs::write(path(), "{{{ not json").unwrap();
            assert!(Saved::load().entries.is_empty());
        });
    }

    #[test]
    fn store_and_load_round_trip() {
        with_state(|_| {
            let s = Saved { entries: vec![entry("kwin", "Window Close", vec![1, 2]), Entry { line: None, ..entry("a.desktop", "_launch", vec![]) }] };
            s.store().unwrap();
            let l = Saved::load();
            assert_eq!(l.entries.len(), 2);
            assert_eq!(l.entries[0].keys, [1, 2]);
            assert_eq!(l.entries[0].line.as_deref(), Some("x,y,z"));
            assert_eq!(l.entries[1].line, None);
            assert!(!path().with_extension("tmp").exists());
        });
    }

    #[test]
    fn storing_empty_removes_the_file() {
        with_state(|_| {
            Saved { entries: vec![entry("a", "b", vec![])] }.store().unwrap();
            assert!(path().exists());
            Saved::default().store().unwrap();
            assert!(!path().exists());
            // and again without a file is fine
            Saved::default().store().unwrap();
        });
    }

    #[test]
    fn original_finds_keys_of_one_action() {
        with_state(|_| {
            Saved { entries: vec![entry("kwin", "A", vec![5]), entry("kwin", "B", vec![6]), entry("other", "A", vec![7])] }.store().unwrap();
            assert_eq!(original(&Action::new("kwin", "B")), Some(vec![6]));
            assert_eq!(original(&Action::new("other", "A")), Some(vec![7]));
            assert_eq!(original(&Action::new("kwin", "C")), None);
        });
    }

    #[test]
    fn original_without_file_is_none() {
        with_state(|_| assert_eq!(original(&Action::new("kwin", "A")), None));
    }

    #[test]
    fn saved_json_is_stable_shape() {
        let s = Saved { entries: vec![entry("kwin", "A", vec![1])] };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["entries"][0]["component"], "kwin");
        assert_eq!(v["entries"][0]["action"], "A");
        assert_eq!(v["entries"][0]["keys"][0], 1);
        assert_eq!(v["entries"][0]["line"], "x,y,z");
    }
}
