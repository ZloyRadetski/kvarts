//! Reads a tree of folders with several threads. The search and the folder size both stand on it;
//! anything else that has to look through a whole tree should too.
use std::{
    collections::VecDeque,
    fs::ReadDir,
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex,
    },
    time::Duration,
};

pub struct Dir {
    pub path: PathBuf,
    /// how many folders below the start
    pub depth: usize,
    /// the disk the folder above is on
    pub dev: u64,
}

struct Todo {
    dirs: VecDeque<Dir>,
    /// folders being read now: they may still bring new ones
    busy: usize,
}

/// More than this many threads gain little even on a fast disk; a hard disk does not mind them either (measured)
const THREADS: usize = 8;

/// Calls `visit` for every folder, from several threads at once; it puts the folders to go into in its last argument.
/// Near folders come first. `go_on` is asked on the calling thread every `every`; false stops the walk, and so does
/// `visit` when it sets its third argument.
/// Returns false when it was stopped.
pub fn walk(
    roots: Vec<Dir>,
    every: Duration,
    visit: impl Fn(&Dir, io::Result<ReadDir>, &AtomicBool, &mut Vec<Dir>) + Sync,
    mut go_on: impl FnMut() -> bool,
) -> bool {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(THREADS);
    let todo = Mutex::new(Todo { dirs: roots.into(), busy: 0 });
    let (work, done) = (Condvar::new(), Condvar::new());
    let stop = AtomicBool::new(false);
    /// Takes the folder off the books even if `visit` panics, or the others would wait for it for ever
    struct Reading<'a> {
        todo: &'a Mutex<Todo>,
        work: &'a Condvar,
        done: &'a Condvar,
        stop: &'a AtomicBool,
        into: Vec<Dir>,
    }
    impl Drop for Reading<'_> {
        fn drop(&mut self) {
            let mut t = self.todo.lock().unwrap_or_else(|e| e.into_inner());
            t.busy -= 1;
            let more = self.into.len();
            t.dirs.extend(self.into.drain(..));
            if t.busy == 0 && t.dirs.is_empty() || self.stop.load(Ordering::Relaxed) {
                self.work.notify_all();
                self.done.notify_all();
            } else if more > 1 {
                self.work.notify_all();
            }
        }
    }
    let worker = || loop {
        let dir = {
            let mut t = todo.lock().unwrap();
            loop {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(d) = t.dirs.pop_front() {
                    t.busy += 1;
                    break d;
                }
                if t.busy == 0 {
                    return;
                }
                t = work.wait(t).unwrap();
            }
        };
        let mut reading = Reading { todo: &todo, work: &work, done: &done, stop: &stop, into: vec![] };
        visit(&dir, std::fs::read_dir(&dir.path), &stop, &mut reading.into);
    };
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(worker);
        }
        let mut t = todo.lock().unwrap();
        while !stop.load(Ordering::Relaxed) && (t.busy > 0 || !t.dirs.is_empty()) {
            let (back, waited) = done.wait_timeout(t, every).unwrap();
            t = back;
            if waited.timed_out() {
                drop(t);
                if !go_on() {
                    stop.store(true, Ordering::Relaxed);
                }
                t = todo.lock().unwrap();
            }
        }
        // those that wait for work must see the stop
        work.notify_all();
        drop(t);
    });
    !stop.load(Ordering::Relaxed)
}
