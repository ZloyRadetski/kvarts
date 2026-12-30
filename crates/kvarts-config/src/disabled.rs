//! Packages that were switched off because they crashed, hung or did not load
//! (docs/ARCHITECTURE.md §7). The list is runtime state, not a setting: it lives in
//! `$XDG_STATE_HOME/kvarts/disabled.toml` (`~/.local/state/kvarts/`), `$KVARTS_STATE_DIR` in tests and dev
//! sessions, and looks like
//!
//! ```toml
//! [panel]
//! my-panel = "crashed 4 times in a minute"
//! ```
//!
//! `slots::resolve` treats a disabled package like one that cannot run: the slot's default is used and the
//! reason is published. `kvarts-shelld` writes the list, Settings ("Enable again") and the notification
//! button remove entries, `kvarts-configd` watches the file.
use std::{collections::BTreeMap, path::PathBuf, time::SystemTime};

/// slot id → package id → why
pub type List = BTreeMap<String, BTreeMap<String, String>>;

/// where Kvarts keeps what is neither a setting nor a cache
pub fn state_dir() -> PathBuf {
    std::env::var_os("KVARTS_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        std::env::var_os("XDG_STATE_HOME").map(|d| PathBuf::from(d).join("kvarts")).unwrap_or_else(|| home.join(".local/state/kvarts"))
    })
}

pub fn path() -> PathBuf {
    state_dir().join("disabled.toml")
}

pub fn load() -> List {
    std::fs::read_to_string(path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

/// why `package` of `slot` is switched off, if it is
pub fn get(slot: &str, package: &str) -> Option<String> {
    load().get(slot)?.get(package).cloned()
}

pub fn mtime() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

fn save(list: &List) -> anyhow::Result<()> {
    let p = path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    // write and rename, so a reader never sees half a file
    let tmp = p.with_extension("toml.tmp");
    std::fs::write(&tmp, toml::to_string(list)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

pub fn disable(slot: &str, package: &str, reason: &str) -> anyhow::Result<()> {
    let mut l = load();
    l.entry(slot.into()).or_default().insert(package.into(), reason.into());
    save(&l)
}

/// true when it was on the list
pub fn enable(slot: &str, package: &str) -> anyhow::Result<bool> {
    let mut l = load();
    let had = l.get_mut(slot).is_some_and(|m| m.remove(package).is_some());
    if had {
        l.retain(|_, m| !m.is_empty());
        save(&l)?;
    }
    Ok(had)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disable_and_enable_again() {
        let d = std::env::temp_dir().join(format!("kvarts-disabled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // SAFETY: this is the only test that touches the variable
        unsafe { std::env::set_var("KVARTS_STATE_DIR", &d) };
        assert_eq!(get("panel", "mine"), None);
        disable("panel", "mine", "crashed 4 times in a minute").unwrap();
        disable("panel", "other", "did not load: \"quoted\"").unwrap();
        assert_eq!(get("panel", "mine").as_deref(), Some("crashed 4 times in a minute"));
        assert_eq!(get("panel", "other").as_deref(), Some("did not load: \"quoted\""));
        assert_eq!(get("launcher", "mine"), None);
        assert!(enable("panel", "mine").unwrap());
        assert!(!enable("panel", "mine").unwrap());
        assert_eq!(get("panel", "mine"), None);
        assert!(enable("panel", "other").unwrap());
        assert!(load().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
