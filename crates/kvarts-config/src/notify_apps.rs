//! The apps that have sent a notification: the daemon notes them, Settings lists them so the system
//! sound can be turned off for each (`look.sound_muted_apps`).
use std::{collections::BTreeMap, path::PathBuf};

/// more than this is not a list anyone would read; a program that renames itself cannot grow the file
const MAX: usize = 200;

fn path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state"));
    base.join("kvarts/notify-apps.json")
}

/// id -> the name the app gave
pub fn load() -> BTreeMap<String, String> {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// what an app is known by: its desktop file, else the name it gives
pub fn id<'a>(desktop_entry: &'a str, app_name: &'a str) -> &'a str {
    if desktop_entry.is_empty() { app_name } else { desktop_entry }
}

/// true when `apps` changed
pub fn add(apps: &mut BTreeMap<String, String>, id: &str, name: &str) -> bool {
    let name = if name.is_empty() { id } else { name };
    if id.is_empty() || apps.get(id).is_some_and(|n| n == name) || (apps.len() >= MAX && !apps.contains_key(id)) {
        return false;
    }
    apps.insert(id.into(), name.into());
    true
}

pub fn note(id: &str, name: &str) {
    let mut apps = load();
    if !add(&mut apps, id, name) {
        return;
    }
    let write = || -> std::io::Result<()> {
        let file = path();
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(&apps)?)?;
        std::fs::rename(tmp, file)
    };
    if let Err(e) = write() {
        eprintln!("notification apps not saved: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_listed_once_and_the_list_is_bounded() {
        let mut a = BTreeMap::new();
        assert_eq!(id("com.ayugram.desktop", "AyuGram"), "com.ayugram.desktop");
        assert_eq!(id("", "notify-send"), "notify-send");
        assert!(add(&mut a, "x", "X"));
        assert!(!add(&mut a, "x", "X"));
        assert!(add(&mut a, "x", "Renamed"));
        assert!(!add(&mut a, "", "nameless"));
        for i in 0..MAX * 2 {
            add(&mut a, &i.to_string(), "");
        }
        assert_eq!(a.len(), MAX);
        assert!(add(&mut a, "x", "X"), "a listed app can still rename");
    }
}
