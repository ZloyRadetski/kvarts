//! Puts a file or folder into a place where something may already be: joins folders, asks about files, and moves
//! between disks so that at any moment every file is whole in at least one place.
use crate::{copy, ops::unique_dest};
use std::{
    fs::Metadata,
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};

/// What has met what
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Files,
    Folders,
    /// a file and a folder: neither can take the place of the other
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// put the new file instead of the old one; for folders, join them
    Replace,
    Skip,
    /// keep both: under this name, or the next free one
    Rename(Option<String>),
    Cancel,
}

/// The job this is done for.
pub trait Watch {
    /// `bytes` more are written; answers `true` to stop.
    fn wrote(&mut self, name: &str, bytes: u64) -> bool;
    fn finished(&mut self, name: &str);
    /// A whole file or folder got there without copying.
    fn renamed(&mut self, dst: &Path);
    fn ask(&mut self, src: &Path, dst: &Path, kind: Kind) -> Answer;
}

/// What a move to another disk has done so far: the originals go only when everything is copied.
#[derive(Default)]
struct Staged {
    created: Vec<PathBuf>,
    sources: Vec<PathBuf>,
    pairs: Vec<(String, String)>,
    copied: bool,
}

pub struct Placer<'w> {
    watch: &'w mut dyn Watch,
    is_move: bool,
    staged: Staged,
    /// `(from, to)` of everything placed, for Undo. A copy that replaced a file is not here: undoing it would leave
    /// neither of the two.
    pub done: Vec<(String, String)>,
}

fn pair(src: &Path, dst: &Path) -> (String, String) {
    (src.display().to_string(), dst.display().to_string())
}

impl<'w> Placer<'w> {
    pub fn new(watch: &'w mut dyn Watch, is_move: bool) -> Self {
        Placer { watch, is_move, staged: Staged::default(), done: vec![] }
    }

    /// `Ok(false)`: cancelled.
    pub fn put(&mut self, src: &Path, dst: &Path) -> Result<bool, String> {
        let mut res = self.place(src, dst.to_path_buf(), false);
        if self.staged.copied
            && res == Ok(true)
            && let Err(e) = copy::sync_fs(dst.parent().unwrap_or(Path::new("/")))
        {
            res = Err(e);
        }
        let staged = std::mem::take(&mut self.staged);
        if res != Ok(true) {
            // the originals are all still there
            for p in staged.created.iter().rev() {
                let _ = if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir(p) } else { std::fs::remove_file(p) };
            }
            return res;
        }
        self.done.extend(staged.pairs);
        for p in &staged.sources {
            let is_dir = p.symlink_metadata().is_ok_and(|m| m.is_dir());
            match if is_dir { std::fs::remove_dir(p) } else { std::fs::remove_file(p) } {
                // something was skipped, or appeared meanwhile
                Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => {}
                Err(e) if res.is_ok() => res = Err(copy::about(p, e)),
                _ => {}
            }
        }
        res
    }

    /// `joining`: inside folders being joined, which needs no more questions about folders.
    fn place(&mut self, src: &Path, mut dst: PathBuf, joining: bool) -> Result<bool, String> {
        let meta = src.symlink_metadata().map_err(|e| copy::about(src, e))?;
        let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if self.watch.wrote(&name, 0) {
            return Ok(false);
        }
        let mut replace = false;
        loop {
            if let Ok(old) = dst.symlink_metadata()
                && !replace
            {
                if (old.dev(), old.ino()) == (meta.dev(), meta.ino()) {
                    // the same file reached by another path
                    return Ok(true);
                }
                let kind = match (meta.is_dir(), old.is_dir()) {
                    (true, true) => Kind::Folders,
                    (false, false) => Kind::Files,
                    _ => Kind::Mixed,
                };
                let answer = if joining && kind == Kind::Folders { Answer::Replace } else { self.watch.ask(src, &dst, kind) };
                let dir = dst.parent().unwrap_or(Path::new("/")).to_path_buf();
                match (answer, kind) {
                    (Answer::Skip, _) => return Ok(true),
                    (Answer::Cancel, _) => return Ok(false),
                    (Answer::Replace, Kind::Folders) => return self.join(src, &dst),
                    (Answer::Replace, Kind::Files) => replace = true,
                    (Answer::Rename(Some(new)), _) => dst = dir.join(new),
                    (Answer::Rename(None), _) | (Answer::Replace, Kind::Mixed) => dst = unique_dest(&dir, &name),
                }
                continue;
            }
            if !self.is_move {
                break;
            }
            match if replace { std::fs::rename(src, &dst) } else { copy::rename_new(src, &dst) } {
                Ok(()) => {
                    self.watch.renamed(&dst);
                    self.done.push(pair(src, &dst));
                    return Ok(true);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && !replace => continue,
                Err(e) if copy::needs_copy(&e) => break,
                Err(e) => return Err(copy::about(src, e)),
            }
        }
        if self.is_move {
            self.removable(src)?;
        }
        let res = self.copy(src, &meta, &dst, replace);
        if self.is_move && matches!(res, Ok(true)) {
            self.staged.pairs.push(pair(src, &dst));
        } else if !self.is_move && !replace && copy::exists(&dst) {
            // half a folder too: Undo then clears it away
            self.done.push(pair(src, &dst));
        }
        res
    }

    /// Do not copy gigabytes only to find that the original cannot be removed.
    fn removable(&self, src: &Path) -> Result<(), String> {
        copy::writable(src.parent().unwrap_or(Path::new("/"))).map_err(|e| copy::about(src, e))
    }

    fn join(&mut self, src: &Path, dst: &Path) -> Result<bool, String> {
        for c in copy::children(src)? {
            if !self.place(&c, dst.join(c.file_name().unwrap_or_default()), true)? {
                return Ok(false);
            }
        }
        if self.is_move {
            self.staged.sources.push(src.to_path_buf());
        }
        Ok(true)
    }

    fn copy(&mut self, src: &Path, meta: &Metadata, dst: &Path, replace: bool) -> Result<bool, String> {
        let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if self.watch.wrote(&name, 0) {
            return Ok(false);
        }
        if meta.is_dir() {
            let list = copy::children(src)?;
            if self.is_move && !list.is_empty() {
                copy::writable(src).map_err(|e| copy::about(src, e))?;
            }
            std::fs::DirBuilder::new().mode(0o700).create(dst).map_err(|e| copy::about(dst, e))?;
            if self.is_move {
                self.staged.created.push(dst.to_path_buf());
            }
            for c in list {
                let m = c.symlink_metadata().map_err(|e| copy::about(&c, e))?;
                if !self.copy(&c, &m, &dst.join(c.file_name().unwrap_or_default()), false)? {
                    return Ok(false);
                }
            }
            copy::apply_meta(dst, meta);
        } else {
            let watch = &mut *self.watch;
            if !copy::copy_leaf(src, meta, dst, replace, &mut |n| watch.wrote(&name, n))? {
                return Ok(false);
            }
            self.watch.finished(&name);
            if self.is_move && !replace {
                self.staged.created.push(dst.to_path_buf());
            }
        }
        if self.is_move {
            self.staged.copied = true;
            self.staged.sources.push(src.to_path_buf());
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::VecDeque, fs::{create_dir_all, read_to_string, write}};

    #[derive(Default)]
    struct Script {
        answers: VecDeque<Answer>,
        asked: Vec<Kind>,
        stop_at: Option<&'static str>,
    }
    impl Watch for Script {
        fn wrote(&mut self, name: &str, _: u64) -> bool {
            self.stop_at == Some(name)
        }
        fn finished(&mut self, _: &str) {}
        fn renamed(&mut self, _: &Path) {}
        fn ask(&mut self, _: &Path, _: &Path, kind: Kind) -> Answer {
            self.asked.push(kind);
            self.answers.pop_front().expect("an unexpected question")
        }
    }
    fn script(a: &[Answer]) -> Script {
        Script { answers: a.iter().cloned().collect(), ..Default::default() }
    }

    /// `from/pics/{a,b,sub/c}` and `to/pics/{a,old,sub/d}`
    fn setup(label: &str) -> PathBuf {
        let t = std::env::temp_dir().join(format!("kvarts-filed-place-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        create_dir_all(t.join("from/pics/sub")).unwrap();
        create_dir_all(t.join("to/pics/sub")).unwrap();
        for (f, s) in [("from/pics/a", "new"), ("from/pics/b", "b"), ("from/pics/sub/c", "c"), ("to/pics/a", "old"), ("to/pics/old", "keep"), ("to/pics/sub/d", "d")] {
            write(t.join(f), s).unwrap();
        }
        t
    }

    #[test]
    fn folders_are_joined_and_nothing_else_is_lost() {
        for is_move in [false, true] {
            let t = setup("join");
            let mut w = script(&[Answer::Replace, Answer::Replace]);
            let mut p = Placer::new(&mut w, is_move);
            assert_eq!(p.put(&t.join("from/pics"), &t.join("to/pics")), Ok(true));
            let done = p.done.len();
            assert_eq!(w.asked, [Kind::Folders, Kind::Files]);
            for (f, s) in [("a", "new"), ("b", "b"), ("old", "keep"), ("sub/c", "c"), ("sub/d", "d")] {
                assert_eq!(read_to_string(t.join("to/pics").join(f)).unwrap(), s);
            }
            assert_eq!(t.join("from/pics").exists(), !is_move);
            assert_eq!(done, if is_move { 3 } else { 2 });
            let _ = std::fs::remove_dir_all(&t);
        }
    }

    #[test]
    fn a_skipped_file_stays_where_it_was() {
        let t = setup("skip");
        let mut w = script(&[Answer::Replace, Answer::Skip]);
        assert_eq!(Placer::new(&mut w, true).put(&t.join("from/pics"), &t.join("to/pics")), Ok(true));
        assert_eq!(read_to_string(t.join("from/pics/a")).unwrap(), "new");
        assert_eq!(read_to_string(t.join("to/pics/a")).unwrap(), "old");
        assert!(!t.join("from/pics/b").exists());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn a_file_never_replaces_a_folder() {
        let t = setup("mixed");
        write(t.join("pics"), "file").unwrap();
        let mut w = script(&[Answer::Replace]);
        assert_eq!(Placer::new(&mut w, false).put(&t.join("pics"), &t.join("to/pics")), Ok(true));
        assert_eq!(w.asked, [Kind::Mixed]);
        assert_eq!(read_to_string(t.join("to/pics (1)")).unwrap(), "file");
        assert_eq!(read_to_string(t.join("to/pics/old")).unwrap(), "keep");
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn a_stopped_replacement_keeps_the_old_file() {
        let t = setup("stop");
        std::fs::set_permissions(t.join("to/pics/a"), std::os::unix::fs::PermissionsExt::from_mode(0o640)).unwrap();
        let mut w = script(&[Answer::Replace]);
        w.stop_at = Some("a");
        assert_eq!(Placer::new(&mut w, false).put(&t.join("from/pics/a"), &t.join("to/pics/a")), Ok(false));
        let meta = t.join("from/pics/a").symlink_metadata().unwrap();
        let dst = t.join("to/pics/a");
        assert_eq!(copy::copy_leaf(&t.join("from/pics/a"), &meta, &dst, true, &mut |_| true), Ok(false));
        assert_eq!(read_to_string(&dst).unwrap(), "old");
        assert_eq!(copy::children(&t.join("to/pics")).unwrap().len(), 3, "no leftovers");
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn moving_onto_the_same_folder_by_a_link_loses_nothing() {
        let t = setup("same");
        std::os::unix::fs::symlink(t.join("from"), t.join("link")).unwrap();
        let mut w = script(&[]);
        assert_eq!(Placer::new(&mut w, true).put(&t.join("from/pics"), &t.join("link/pics")), Ok(true));
        assert_eq!(read_to_string(t.join("from/pics/a")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&t);
    }

    /// A real move between two disks, where the machine has them.
    #[test]
    fn a_move_to_another_disk_is_all_or_nothing() {
        let shm = Path::new("/dev/shm");
        let t = setup("disk");
        if !shm.is_dir() || shm.metadata().unwrap().dev() == t.metadata().unwrap().dev() {
            return;
        }
        let far = shm.join(format!("kvarts-filed-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&far);
        create_dir_all(&far).unwrap();
        let src = t.join("from/pics");
        let mut w = Script { stop_at: Some("c"), ..Default::default() };
        assert_eq!(Placer::new(&mut w, true).put(&src, &far.join("pics")), Ok(false));
        assert!(src.join("a").exists() && src.join("sub/c").exists());
        assert!(!far.join("pics").exists(), "a cancelled move leaves nothing behind");

        let old = src.join("a").metadata().unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut w = script(&[]);
        assert_eq!(Placer::new(&mut w, true).put(&src, &far.join("pics")), Ok(true));
        assert!(!src.exists());
        assert_eq!(read_to_string(far.join("pics/sub/c")).unwrap(), "c");
        assert_eq!(far.join("pics/a").metadata().unwrap().modified().unwrap(), old, "the date is kept");
        let _ = std::fs::remove_dir_all(&t);
        let _ = std::fs::remove_dir_all(&far);
    }
}
