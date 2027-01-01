//! The shelf: what was put aside to be used in a moment. Files stay where they are, only their paths are kept;
//! a picture or a text without a file, and a file that would vanish with the session, is kept as an own copy in
//! ~/.local/state/kvarts/shelf/, readable by the user only.
use crate::{Core, act, fs, ops, thumbs};
use kvarts_config::i18n::tr;
use kvarts_ipc::{
    Client,
    undo::{UNDO_FOR, Undo},
};
use kvarts_proto::{FileAct, FileEvent, ShelfItem, ShelfKind, ShelfView, uri};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

/// a package needs it to see or use the shelf
pub const PERMISSION: &str = "shelf";
/// Somebody who was given an own file may read it only later (a page that uploads on "Send").
const LINGER: Duration = Duration::from_secs(24 * 3600);

pub struct Limits {
    items: usize,
    own_bytes: u64,
}

impl Limits {
    fn load() -> Self {
        let st = kvarts_config::Store::load();
        Limits { items: st.get_f64("shelf.max", 50.0).clamp(1.0, 500.0) as usize, own_bytes: st.get_f64("shelf.own_mb", 200.0).clamp(1.0, 10_000.0) as u64 * 1024 * 1024 }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// newest first
    items: Vec<ShelfItem>,
    view: ShelfView,
    last: u64,
}

pub struct Shelf {
    dir: PathBuf,
    /// files under it do not outlive the session
    temporary: PathBuf,
    st: Mutex<Saved>,
    watchers: Mutex<HashMap<u64, Client<FileEvent>>>,
    /// what was taken off last, with where it lay
    removed: Undo<Vec<(usize, ShelfItem)>>,
}

fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| fs::home_dir().join(".local/state"));
    base.join("kvarts/shelf")
}

/// Where the shell puts pictures that were dropped without a file; they are taken from here at once.
fn drops() -> PathBuf {
    kvarts_ipc::runtime_dir().join("drops")
}

fn private_dir(dir: &Path) {
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir);
}

fn is_link(text: &str) -> bool {
    let t = text.trim();
    ["http://", "https://", "ftp://"].iter().any(|s| t.starts_with(s)) && !t.contains(char::is_whitespace)
}

impl Shelf {
    pub fn load() -> Self {
        private_dir(&drops());
        let temporary = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(kvarts_ipc::runtime_dir);
        Self::at(state_dir(), temporary)
    }

    fn at(dir: PathBuf, temporary: PathBuf) -> Self {
        let mut st: Saved = std::fs::read(dir.join("shelf.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // a shelf from before a restart grabs nothing
        st.view.keys = false;
        let shelf = Shelf { dir, temporary, st: Mutex::new(st), watchers: Mutex::default(), removed: Undo::default() };
        shelf.sweep(&shelf.st.lock().unwrap());
        shelf
    }

    fn save(&self, st: &Saved) {
        let write = || -> std::io::Result<()> {
            private_dir(&self.dir);
            let (file, tmp) = (self.dir.join("shelf.json"), self.dir.join("shelf.json.tmp"));
            std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?.write_all(&serde_json::to_vec(st)?)?;
            std::fs::rename(tmp, file)
        };
        if let Err(e) = write() {
            eprintln!("kvarts-filed: the shelf was not saved: {e}");
        }
    }

    fn own_dir(&self) -> PathBuf {
        self.dir.join("files")
    }

    /// Own files nothing on the shelf refers to any more, once nobody can still be reading them
    fn sweep(&self, st: &Saved) {
        for f in std::fs::read_dir(self.own_dir()).into_iter().flatten().flatten() {
            let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > LINGER));
            if old && !st.items.iter().any(|i| i.own && Path::new(&i.path) == f.path()) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    fn own_size(&self) -> u64 {
        std::fs::read_dir(self.own_dir()).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()
    }

    /// A copy of its own of `from`; Err = why not
    fn keep(&self, from: &Path, id: u64, limits: &Limits) -> Result<PathBuf, String> {
        let size = std::fs::metadata(from).map_err(|e| e.to_string())?.len();
        if self.own_size() + size > limits.own_bytes {
            return Err(tr("The shelf has no room for more pictures of its own"));
        }
        private_dir(&self.own_dir());
        // the name is what the file will be called where it is dropped
        let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let to = self.own_dir().join(format!("{id}-{name}"));
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
        // it is the shelf's from now on, whatever its age
        if let Ok(f) = std::fs::File::options().write(true).open(&to) {
            let _ = f.set_modified(SystemTime::now());
        }
        Ok(to)
    }

    /// Err = what could not be put there, for the user to read
    fn add(&self, paths: &[String], text: &str, limits: &Limits) -> Result<(), String> {
        let mut st = self.st.lock().unwrap();
        let mut failed = Ok(());
        let text = text.trim();
        let mut new: Vec<ShelfItem> = vec![];
        // those that were there already
        let mut again = 0;
        for p in paths {
            let Some(path) = uri::local(p) else { continue };
            if new.iter().any(|i| Path::new(&i.path) == path) {
                continue;
            }
            // put there again: it goes to the front as it was
            if let Some(at) = st.items.iter().position(|i| Path::new(&i.path) == path) {
                new.insert(again, st.items.remove(at));
                again += 1;
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            st.last += 1;
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let mut item = ShelfItem { id: st.last, name, path: path.display().to_string(), ..Default::default() };
            if path.starts_with(&self.temporary) && meta.is_file() {
                match self.keep(&path, item.id, limits) {
                    Ok(own) => (item.path, item.own, item.kind) = (own.display().to_string(), true, ShelfKind::Image),
                    Err(e) => {
                        failed = Err(e);
                        continue;
                    }
                }
            }
            new.push(item);
        }
        if paths.is_empty() && !text.is_empty() {
            // cap shelf text items at 128 KiB so huge pastes cannot bloat RAM or shelf.json
            let text = if text.len() > 128 * 1024 { &text[..text.floor_char_boundary(128 * 1024)] } else { text };
            let kind = if is_link(text) { ShelfKind::Link } else { ShelfKind::Text };
            match st.items.iter().position(|i| i.kind == kind && i.text == text) {
                Some(at) => new.push(st.items.remove(at)),
                None => {
                    st.last += 1;
                    let name = text.lines().next().unwrap_or_default().chars().take(80).collect();
                    new.push(ShelfItem { id: st.last, kind, text: text.into(), name, ..Default::default() });
                }
            }
        }
        let room = limits.items.saturating_sub(st.items.len());
        if new.len() > room {
            new.truncate(room);
            failed = Err(tr("The shelf is full"));
        }
        st.items.splice(0..0, new);
        self.save(&st);
        failed
    }

    /// The number of this removal, to end its time with; None = nothing was taken off
    fn remove(&self, ids: &[u64], stay: bool) -> Option<u64> {
        let mut st = self.st.lock().unwrap();
        let gone: Vec<(usize, ShelfItem)> = st.items.iter().enumerate().filter(|(_, i)| ids.contains(&i.id)).map(|(at, i)| (at, i.clone())).collect();
        for (_, i) in gone.iter().filter(|(_, i)| i.own) {
            // from now on it lingers
            if let Ok(f) = std::fs::File::options().write(true).open(&i.path) {
                let _ = f.set_modified(SystemTime::now());
            }
        }
        st.items.retain(|i| !ids.contains(&i.id));
        // an empty shelf goes away
        st.view.open &= stay || !st.items.is_empty();
        st.view.keys &= st.view.open;
        self.sweep(&st);
        self.save(&st);
        (!gone.is_empty()).then(|| self.removed.keep(gone).0)
    }

    /// Back where they lay; false = there is nothing to bring back
    fn undo(&self) -> bool {
        let Ok(Some(gone)) = self.removed.take() else { return false };
        let mut st = self.st.lock().unwrap();
        for (at, item) in gone {
            // put there again in the meantime
            let there = st.items.iter().any(|i| if item.path.is_empty() { i.kind == item.kind && i.text == item.text } else { i.path == item.path });
            if !there {
                let at = at.min(st.items.len());
                st.items.insert(at, item);
            }
        }
        st.view.open = true;
        self.save(&st);
        true
    }

    /// The time of a removal is over
    fn expire(&self, n: u64) {
        if self.removed.expire(n).is_some() {
            self.sweep(&self.st.lock().unwrap());
        }
    }

    fn change(&self, f: impl FnOnce(&mut Saved)) {
        let mut st = self.st.lock().unwrap();
        f(&mut st);
        self.save(&st);
    }

    /// What is there now, with what the disk says about it. Blocking.
    fn event(&self) -> FileEvent {
        let (mut items, view) = {
            let st = self.st.lock().unwrap();
            (st.items.clone(), st.view.clone())
        };
        items.iter_mut().for_each(look);
        FileEvent::Shelf { items, view }
    }

    fn send(&self, e: &FileEvent) {
        for w in self.watchers.lock().unwrap().values() {
            w.send(e.clone());
        }
    }

    pub fn gone(&self, id: u64) {
        self.watchers.lock().unwrap().remove(&id);
    }

    fn chosen(&self, ids: &[u64]) -> Vec<ShelfItem> {
        self.st.lock().unwrap().items.iter().filter(|i| ids.contains(&i.id)).cloned().collect()
    }
}

/// Fill in what is not stored
fn look(i: &mut ShelfItem) {
    if i.path.is_empty() {
        i.icon = if i.kind == ShelfKind::Link { "text-html" } else { "text-x-generic" }.into();
        return;
    }
    let path = Path::new(&i.path);
    let Ok(m) = std::fs::metadata(path) else {
        i.missing = true;
        i.icon = "image-missing".into();
        return;
    };
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    (i.is_dir, i.size, i.missing) = (m.is_dir(), m.len(), false);
    i.icon = fs::classify(&ext, i.is_dir).2.into();
    if !i.is_dir {
        let time = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        i.thumb = thumbs::any_cached_thumb(path, time);
    }
}

impl Core {
    /// Tell everybody what is on the shelf; again when thumbnails that were missing are made
    fn shelf_changed(self: &Arc<Self>) {
        let core = self.clone();
        tokio::task::spawn_blocking(move || {
            // two at once could arrive in the wrong order
            static ONE: Mutex<()> = Mutex::new(());
            let bare: Vec<PathBuf> = {
                let _one = ONE.lock().unwrap();
                let e = core.shelf.event();
                core.shelf.send(&e);
                let FileEvent::Shelf { items, .. } = e else { return };
                items.iter().filter(|i| !i.path.is_empty() && !i.missing && !i.is_dir && i.thumb.is_empty()).map(|i| i.path.clone().into()).collect()
            };
            let made = bare.iter().filter(|p| thumbs::generate(p, thumbs::ThumbSize::Large, true).is_some()).count();
            if made > 0 {
                let _one = ONE.lock().unwrap();
                core.shelf.send(&core.shelf.event());
            }
        });
    }

    pub fn shelf_watch(self: &Arc<Self>, from: &Client<FileEvent>) {
        self.shelf.watchers.lock().unwrap().insert(from.id, from.clone());
        self.shelf_changed();
    }

    /// Put things there; `from` hears what went wrong. `show` opens a shelf that was closed.
    pub fn shelf_add(self: &Arc<Self>, paths: Vec<String>, text: String, show: bool, from: Option<Client<FileEvent>>) {
        let core = self.clone();
        tokio::task::spawn_blocking(move || {
            let done = core.shelf.add(&paths, &text, &Limits::load());
            // pictures the shell wrote down only to hand them over
            for p in paths.iter().filter_map(|p| uri::local(p)).filter(|p| p.parent() == Some(&drops())) {
                let _ = std::fs::remove_file(p);
            }
            if show {
                core.shelf.change(|s| s.view.open |= !s.items.is_empty());
            }
            if let Err(error) = done {
                eprintln!("kvarts-filed: shelf: {error}");
                if let Some(c) = from {
                    c.send(FileEvent::ShelfRefused { error });
                }
            }
            core.shelf_changed();
        });
    }

    pub fn shelf_remove(self: &Arc<Self>, ids: &[u64], stay: bool) {
        if let Some(n) = self.shelf.remove(ids, stay) {
            let core = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(UNDO_FOR).await;
                core.shelf.expire(n);
            });
        }
        self.shelf_changed();
    }

    pub fn shelf_undo(self: &Arc<Self>) {
        if self.shelf.undo() {
            self.shelf_changed();
        }
    }

    pub fn shelf_pin(self: &Arc<Self>, ids: &[u64], pinned: bool) {
        self.shelf.change(|s| s.items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.pinned = pinned));
        self.shelf_changed();
    }

    /// `open`: None = the other way round. `at`: the pointer, when it should come to it
    pub fn shelf_show(self: &Arc<Self>, open: Option<bool>, at: Option<(f64, f64, String)>) {
        self.shelf.change(|s| {
            s.view.open = open.unwrap_or(!s.view.open || s.view.folded);
            s.view.near = false;
            // only the bare toggle is the shortcut
            s.view.keys = s.view.open && open.is_none() && at.is_none();
            if s.view.open {
                s.view.folded = false;
            }
            if let Some((x, y, output)) = at {
                s.view = ShelfView { open: s.view.open, folded: false, near: true, keys: false, x, y, output };
            }
        });
        self.shelf_changed();
    }

    /// Where the user has left it. Not announced: it comes from the one who draws it.
    pub fn shelf_place(&self, view: ShelfView) {
        self.shelf.change(|s| s.view = ShelfView { near: false, keys: s.view.keys && view.open, ..view });
    }

    pub fn shelf_act(self: &Arc<Self>, ids: &[u64], what: FileAct) {
        let items = self.shelf.chosen(ids);
        let paths: Vec<String> = items.iter().filter(|i| !i.path.is_empty()).map(|i| i.path.clone()).collect();
        match what {
            // they are there already; and the shelf never touches the originals
            FileAct::Shelf | FileAct::Trash => {}
            FileAct::Copy if paths.is_empty() => {
                let text = items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join("\n");
                tokio::task::spawn_blocking(move || act::copy_text(&text));
            }
            FileAct::Open => {
                for l in items.iter().filter(|i| i.kind == ShelfKind::Link && is_link(&i.text)) {
                    let _ = ops::open_file(&l.text);
                }
                act::run(self, what, paths);
            }
            FileAct::Archive => {
                // beside the first real file: nobody would find it in the shelf's own folder
                let beside = items.iter().find(|i| !i.own && !i.path.is_empty()).and_then(|i| Path::new(&i.path).parent()).map_or_else(fs::home_dir, Path::to_path_buf);
                act::archive(self, paths, &beside);
            }
            _ => act::run(self, what, paths),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { items: 4, own_bytes: 10 };

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("kvarts-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("run")).unwrap();
        Dir(d)
    }
    fn shelf(d: &Dir) -> Shelf {
        Shelf::at(d.0.join("state"), d.0.join("run"))
    }
    fn file(d: &Dir, name: &str, text: &str) -> String {
        let p = d.0.join(name);
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
    }
    fn names(s: &Shelf) -> Vec<String> {
        s.st.lock().unwrap().items.iter().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn survives_a_restart_and_keeps_links_not_copies() {
        let d = dir("restart");
        let (a, b) = (file(&d, "a", "1"), file(&d, "b", "2"));
        let s = shelf(&d);
        s.add(&[a.clone()], "", &LIMITS).unwrap();
        s.add(&[uri::of(Path::new(&b))], "", &LIMITS).unwrap();
        s.add(&[], " https://kde.org ", &LIMITS).unwrap();
        // again: to the front, not twice
        s.add(&[a.clone()], "", &LIMITS).unwrap();
        drop(s);
        let s = shelf(&d);
        assert_eq!(names(&s), ["a", "https://kde.org", "b"]);
        assert_eq!(s.st.lock().unwrap().items[1].kind, ShelfKind::Link);
        assert!(!s.own_dir().exists());
        std::fs::remove_file(&a).unwrap();
        let FileEvent::Shelf { items, .. } = s.event() else { panic!() };
        assert!(items[0].missing && !items[2].missing, "a file that is gone is marked, not dropped");
    }

    #[test]
    fn a_temporary_file_is_copied_within_the_limit() {
        let d = dir("own");
        let (small, big) = (file(&d, "run/shot.png", "12345678"), file(&d, "run/big.png", "12345678"));
        let s = shelf(&d);
        s.add(&[small.clone()], "", &LIMITS).unwrap();
        std::fs::remove_file(&small).unwrap();
        assert!(s.add(&[big], "", &LIMITS).is_err());
        let it = s.chosen(&[1]).remove(0);
        assert!(it.own && it.path.ends_with("1-shot.png") && it.name == "shot.png");
        s.st.lock().unwrap().view.open = true;
        s.remove(&[1], false);
        assert!(!s.st.lock().unwrap().view.open, "an empty shelf goes away");
        assert!(Path::new(&it.path).exists(), "who was given it may still be reading");
        std::fs::File::options().write(true).open(&it.path).unwrap().set_modified(SystemTime::now() - 2 * LINGER).unwrap();
        s.remove(&[], false);
        assert!(!Path::new(&it.path).exists());
    }

    #[test]
    fn what_was_taken_off_last_comes_back_where_it_lay() {
        let d = dir("undo");
        let s = shelf(&d);
        let all: Vec<String> = ["a", "b", "c"].iter().map(|n| file(&d, n, "")).collect();
        s.add(&all, "", &LIMITS).unwrap();
        s.st.lock().unwrap().view.open = true;
        assert!(!s.undo(), "nothing was taken off yet");
        s.remove(&[1], true);
        let second = s.remove(&[2], true).unwrap();
        assert!(s.undo(), "only the last removal");
        assert_eq!(names(&s), ["b", "c"]);
        assert!(!s.undo());
        let all_gone = s.remove(&[2, 3], true).unwrap();
        assert!(s.st.lock().unwrap().view.open, "it stays for taking back");
        assert!(!std::fs::read_to_string(s.dir.join("shelf.json")).unwrap().contains("\"b\""), "gone from disk at once");
        s.expire(second);
        assert!(s.undo(), "the time of an older one ends nothing");
        assert_eq!(names(&s), ["b", "c"]);
        let n = s.remove(&[2], true).unwrap();
        s.expire(n);
        assert!(!s.undo() && n > all_gone);
    }

    #[test]
    fn a_full_shelf_says_so() {
        let d = dir("full");
        let s = shelf(&d);
        let all: Vec<String> = (0..6).map(|i| file(&d, &i.to_string(), "")).collect();
        assert!(s.add(&all, "", &LIMITS).is_err());
        assert_eq!(names(&s), ["0", "1", "2", "3"]);
        assert!(s.add(&all[..1], "", &LIMITS).is_ok(), "what is there already needs no room");
        assert!(all.iter().all(|p| Path::new(p).exists()), "the originals are never touched");
    }

    #[test]
    fn only_a_single_address_is_a_link() {
        assert!(is_link("https://a.b/c?d"));
        assert!(!is_link("see https://a.b") && !is_link("https://a.b and c") && !is_link("file:///etc"));
    }
}
