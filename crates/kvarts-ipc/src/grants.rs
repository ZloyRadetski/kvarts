//! Which permissions the UI process of a slot has (docs/ARCHITECTURE.md §6). `kvarts-configd` writes
//! `<runtime_dir>/grants.json` (`{"panel": ["windows.read", …], …}`) from the manifests of the packages
//! in use; the daemons refuse a slot's process what its packages did not declare. Everyone else
//! (Settings, `kvarts-ctl`, programs started from the panel) is not limited. This is transparency,
//! not a sandbox: QML can do what the slot process can.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

/// what each restricted slot may do
pub type Grants = BTreeMap<String, Vec<String>>;

pub fn file() -> std::path::PathBuf {
    crate::runtime_dir().join("grants.json")
}

/// the slot of a `/proc/<pid>/cgroup` text:
/// `…/kvarts-slot@panel.service` → `panel`
/// `…/kvarts-ext@foo.service` or `…/kvarts-ext-gpu@foo.service` → `ext:foo`
fn slot_of_cgroup(cgroup: &str) -> Option<String> {
    cgroup.split('/').find_map(|p| {
        let p = p.trim();
        if let Some(s) = p.strip_prefix("kvarts-slot@").and_then(|s| s.strip_suffix(".service")) {
            return Some(s.to_string());
        }
        if let Some(s) = p.strip_prefix("kvarts-ext-gpu@").and_then(|s| s.strip_suffix(".service")) {
            return Some(format!("ext:{s}"));
        }
        if let Some(s) = p.strip_prefix("kvarts-ext@").and_then(|s| s.strip_suffix(".service")) {
            return Some(format!("ext:{s}"));
        }
        None
    })
}

/// the slot whose UI process `pid` is; `None` = not a shell process, not limited
pub fn slot_of_pid(pid: i32) -> Option<String> {
    let read = |f: &str| std::fs::read_to_string(Path::new("/proc").join(pid.to_string()).join(f)).ok();
    // the program file, not `comm`: any program may rename itself, none can change what it was started from
    let exe = std::fs::read_link(Path::new("/proc").join(pid.to_string()).join("exe")).ok()?;
    if exe.file_name().and_then(|n| n.to_str()).map(|n| n.trim_end_matches(" (deleted)")) != Some("quickshell") {
        return None;
    }
    slot_of_cgroup(&read("cgroup")?)
}

struct Cached {
    path: PathBuf,
    mtime: Option<SystemTime>,
    grants: Arc<Grants>,
}

fn current() -> Arc<Grants> {
    static CACHE: Mutex<Option<Cached>> = Mutex::new(None);
    let path = file();
    let mut cache = CACHE.lock().unwrap();
    // looked at every time: what is taken away must not be usable a moment longer
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    if let Some(c) = cache.as_ref() {
        if c.path == path && c.mtime == mtime {
            return Arc::clone(&c.grants);
        }
    }
    let grants = Arc::new(
        mtime
            .and_then(|_| std::fs::read_to_string(&path).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default(),
    );
    *cache = Some(Cached { path, mtime, grants: Arc::clone(&grants) });
    grants
}

/// a slot that is not listed (no packages: the wallpaper; or configd has not written yet) is not limited;
/// unknown standalone extensions (`ext:*`) fail closed
pub fn allows(grants: &Grants, slot: Option<&str>, permission: &str) -> bool {
    match slot {
        None => true,
        Some(s) => match grants.get(s) {
            Some(have) => have.iter().any(|p| p == permission),
            None => !s.starts_with("ext:"),
        },
    }
}

/// a "permission" no package can declare or be given: the command is for programs outside the shell slots only
pub const NOT_FOR_SLOTS: &str = "not-for-slots";

/// may the client of `slot` use `permission` now?
pub fn may(slot: Option<&str>, permission: &str) -> bool {
    slot.is_none() || (permission != NOT_FOR_SLOTS && allows(&current(), slot, permission))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_slot_processes_are_limited_to_what_they_declared() {
        assert_eq!(slot_of_cgroup("0::/user.slice/x/session.slice/kvarts-slot@panel.service\n").as_deref(), Some("panel"));
        assert_eq!(slot_of_cgroup("0::/user.slice/x/session.slice/kvarts-ext@activate-linux.service\n").as_deref(), Some("ext:activate-linux"));
        assert_eq!(slot_of_cgroup("0::/user.slice/x/session.slice/kvarts-ext-gpu@shader.service\n").as_deref(), Some("ext:shader"));
        assert_eq!(slot_of_cgroup("0::/user.slice/x/app.slice/konsole.scope\n"), None);
        let g = Grants::from([
            ("panel".to_string(), vec!["windows.read".to_string()]),
            ("ext:activate-linux".to_string(), vec![]),
            ("ext:helper".to_string(), vec!["media".to_string()]),
        ]);
        assert!(allows(&g, Some("panel"), "windows.read"));
        assert!(!allows(&g, Some("panel"), "session"));
        assert!(!allows(&g, Some("ext:activate-linux"), "windows.read"));
        assert!(!allows(&g, Some("ext:unknown"), "windows.read"));
        assert!(allows(&g, Some("ext:helper"), "media"));
        assert!(!allows(&g, Some("ext:helper"), "session"));
        assert!(allows(&g, Some("wallpaper"), "session"));
        assert!(allows(&g, None, "session"));
        assert!(may(None, NOT_FOR_SLOTS));
        assert!(!may(Some("panel"), NOT_FOR_SLOTS) && !may(Some("wallpaper"), NOT_FOR_SLOTS) && !may(Some("ext:helper"), NOT_FOR_SLOTS));
    }
}
