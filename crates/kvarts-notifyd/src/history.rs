//! What was notified, kept after the popups are gone, and the "do not disturb" switch.
//! Saved in ~/.local/state/kvarts/notifications.json, readable by the user only: messages are private.
use kvarts_proto::{HistoryItem, Notification};
use serde::{Deserialize, Serialize};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    /// oldest first
    pub items: Vec<HistoryItem>,
    pub dnd: bool,
    #[serde(skip)]
    file: PathBuf,
}

pub fn path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state"));
    base.join("kvarts/notifications.json")
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl History {
    pub fn load(file: PathBuf) -> Self {
        let mut h: History = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        h.file = file;
        // buttons answer a program that waited for them; after a restart nobody does
        for x in &mut h.items {
            x.notification.actions.clear();
            x.notification.has_default = false;
        }
        h
    }

    pub fn save(&self) {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.file.with_extension("tmp");
            std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?.write_all(&serde_json::to_vec(self)?)?;
            std::fs::rename(tmp, &self.file)
        };
        if let Err(e) = write() {
            eprintln!("history not saved: {e}");
        }
    }

    /// The newest goes last; one with the same id takes the old one's place. 0 keeps nothing.
    pub fn add(&mut self, notification: Notification, time: u64, keep: usize) {
        self.forget(notification.id);
        self.items.push(HistoryItem { notification, time, seen: false });
        let extra = self.items.len().saturating_sub(keep);
        self.items.drain(..extra);
    }

    /// Takes its buttons away: the program no longer waits for them; false = it had none
    pub fn strip(&mut self, id: u32) -> bool {
        let Some(n) = self.items.iter_mut().map(|x| &mut x.notification).find(|n| n.id == id) else { return false };
        let had = n.has_default || !n.actions.is_empty();
        n.actions.clear();
        n.has_default = false;
        had
    }

    pub fn has(&self, id: u32) -> bool {
        self.items.iter().any(|x| x.notification.id == id)
    }

    pub fn forget(&mut self, id: u32) -> bool {
        let n = self.items.len();
        self.items.retain(|x| x.notification.id != id);
        self.items.len() != n
    }

    /// Takes out what `which` says and hands it over: it is kept for `undo`
    pub fn take(&mut self, which: impl Fn(&HistoryItem) -> bool) -> Vec<HistoryItem> {
        let (gone, rest) = self.items.drain(..).partition(|x| which(x));
        self.items = rest;
        gone
    }

    /// Removed entries come back to their place by time; false = none did
    pub fn restore(&mut self, items: Vec<HistoryItem>, keep: usize) -> bool {
        let n = self.items.len();
        for x in items {
            // one that took its id since then stays
            if !self.items.iter().any(|y| y.notification.id == x.notification.id) {
                self.items.push(x);
            }
        }
        let came = self.items.len() != n;
        self.items.sort_by_key(|x| x.time);
        let extra = self.items.len().saturating_sub(keep);
        self.items.drain(..extra);
        came
    }

    pub fn see(&mut self) -> bool {
        let new = self.items.iter().any(|x| !x.seen);
        self.items.iter_mut().for_each(|x| x.seen = true);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, summary: &str) -> Notification {
        Notification { id, summary: summary.into(), ..Default::default() }
    }

    #[test]
    fn keeps_the_newest_and_survives_a_restart() {
        let file = std::env::temp_dir().join(format!("kvarts-history-{}/n.json", std::process::id()));
        let mut h = History::load(file.clone());
        for id in 1..=4 {
            h.add(note(id, "a"), id as u64, 3);
        }
        h.add(note(2, "replaced"), 5, 3);
        h.dnd = true;
        h.save();
        let again = History::load(file.clone());
        assert_eq!(again.items.iter().map(|x| x.notification.id).collect::<Vec<_>>(), [3, 4, 2]);
        assert_eq!(again.items[2].notification.summary, "replaced");
        assert!(again.dnd);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn seen_and_forgotten() {
        let mut h = History::default();
        h.add(note(1, "a"), 1, 10);
        assert!(h.see() && !h.see());
        assert!(h.forget(1) && !h.forget(1));
        h.add(note(2, "b"), 2, 0);
        assert!(h.items.is_empty() && h.take(|_| true).is_empty());
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn note(id: u32) -> Notification {
        Notification { id, summary: format!("s{id}"), ..Default::default() }
    }
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-notify-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("sub/n.json")
    }
    fn ids(h: &History) -> Vec<u32> {
        h.items.iter().map(|x| x.notification.id).collect()
    }

    #[test]
    fn add_appends_newest_last_with_time_and_unseen() {
        let mut h = History::default();
        h.add(note(1), 10, 5);
        h.add(note(2), 20, 5);
        assert_eq!(ids(&h), [1, 2]);
        assert_eq!((h.items[1].time, h.items[1].seen), (20, false));
    }

    #[test]
    fn same_id_moves_to_the_end_and_is_unseen_again() {
        let mut h = History::default();
        h.add(note(1), 1, 5);
        h.add(note(2), 2, 5);
        h.see();
        h.add(note(1), 3, 5);
        assert_eq!(ids(&h), [2, 1]);
        assert!(!h.items[1].seen);
        assert!(h.items[0].seen);
    }

    #[test]
    fn what_was_cleared_comes_back_in_its_place() {
        let mut h = History::default();
        for i in 1..=3 {
            h.add(note(i), i as u64, 5);
        }
        let one = h.take(|x| x.notification.id == 2);
        assert_eq!(ids(&h), [1, 3]);
        assert!(h.restore(one.clone(), 5));
        assert_eq!(ids(&h), [1, 2, 3]);
        assert!(!h.restore(one, 5), "not twice");
        let all = h.take(|_| true);
        h.add(note(4), 4, 5);
        assert!(h.restore(all, 3));
        assert_eq!(ids(&h), [2, 3, 4], "the limit holds");
    }

    #[test]
    fn keep_limits_drop_oldest() {
        let mut h = History::default();
        for i in 1..=10 {
            h.add(note(i), i as u64, 4);
        }
        assert_eq!(ids(&h), [7, 8, 9, 10]);
        h.add(note(11), 11, 1);
        assert_eq!(ids(&h), [11]);
    }

    #[test]
    fn replacing_at_the_limit_keeps_everyone_else() {
        let mut h = History::default();
        for i in 1..=3 {
            h.add(note(i), 1, 3);
        }
        h.add(note(2), 2, 3);
        assert_eq!(ids(&h), [1, 3, 2]);
    }

    #[test]
    fn forget_and_clear_report_changes() {
        let mut h = History::default();
        assert!(h.take(|_| true).is_empty());
        h.add(note(1), 1, 5);
        h.add(note(2), 1, 5);
        assert!(!h.forget(9));
        assert!(h.forget(1));
        assert_eq!(ids(&h), [2]);
        assert_eq!(h.take(|_| true).len(), 1);
        assert!(h.items.is_empty());
    }

    #[test]
    fn see_only_reports_new_items() {
        let mut h = History::default();
        assert!(!h.see());
        h.add(note(1), 1, 5);
        assert!(h.see());
        assert!(!h.see());
        h.add(note(2), 2, 5);
        assert!(h.see());
        assert!(h.items.iter().all(|x| x.seen));
    }

    #[test]
    fn load_of_missing_or_corrupt_file_is_empty() {
        let p = tmp("corrupt");
        assert!(History::load(p.clone()).items.is_empty());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"{ not json").unwrap();
        let h = History::load(p.clone());
        assert!(h.items.is_empty() && !h.dnd);
        let _ = std::fs::remove_dir_all(p.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn load_tolerates_missing_fields() {
        let p = tmp("partial");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, br#"{"dnd":true}"#).unwrap();
        let h = History::load(p.clone());
        assert!(h.dnd && h.items.is_empty());
        std::fs::write(&p, br#"{"items":[{"id":5,"summary":"x"}]}"#).unwrap();
        let h = History::load(p.clone());
        assert_eq!(ids(&h), [5]);
        assert!(!h.items[0].seen);
        let _ = std::fs::remove_dir_all(p.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn save_is_private_creates_dirs_and_leaves_no_tmp() {
        use std::os::unix::fs::PermissionsExt;
        let p = tmp("save");
        let mut h = History::load(p.clone());
        h.add(note(1), 1, 5);
        h.save();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!p.with_extension("tmp").exists());
        h.dnd = true;
        h.save();
        assert!(History::load(p.clone()).dnd);
        let _ = std::fs::remove_dir_all(p.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn the_file_path_is_not_serialized() {
        let p = tmp("nofile");
        let h = History::load(p);
        let v: serde_json::Value = serde_json::to_value(&h).unwrap();
        assert!(v.get("file").is_none());
        assert!(v.get("items").is_some() && v.get("dnd").is_some());
    }

    #[test]
    fn seen_flag_survives_a_restart() {
        let p = tmp("seen");
        let mut h = History::load(p.clone());
        h.add(note(1), 1, 5);
        h.see();
        h.save();
        assert!(History::load(p.clone()).items[0].seen);
        let _ = std::fs::remove_dir_all(p.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now() > 1_577_836_800);
    }
}
