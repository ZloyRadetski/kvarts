//! kvarts-filed — the file chooser daemon (`files.sock`).
//!
//! * Coordinates open / save / folder dialog requests from QML packages (`FilePick`), Rust apps
//!   (`kvarts-settings`, `kvarts-dialog`), and (in Phase 5) the XDG Desktop Portal (`FileChooser`).
//! * Serves directory listings, places, bookmarks, mkdir, preview metadata, and FreeDesktop
//!   thumbnails exclusively to the trusted `file-picker` slot process (`kvarts-slot@file-picker.service`).
//! * Unprivileged UI slots (panel, wallpaper, launcher, widgets) may only submit `PickFile` and receive
//!   the paths explicitly accepted by the user.
mod act;
mod archive;
mod convert;
mod copy;
mod fm1;
mod fs;
mod marks;
mod meta;
mod ops;
mod peek;
mod place;
mod portal;
mod queue;
mod shelf;
mod thumbs;
mod trash;
mod udisks;
mod walk;

use anyhow::Result;
use kvarts_ipc::Client;
use kvarts_proto::{FileCommand, FileEvent};
use std::{
    collections::HashMap,
    os::unix::io::{AsFd, AsRawFd, BorrowedFd, RawFd},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::sync::{broadcast, mpsc, Semaphore};

const MAX_THUMBS_BATCH: usize = 64;

pub enum WatchCmd {
    Set { key: String, dir: String },
    ClearPrefix(String),
}

#[derive(Default)]
struct Clipboard {
    op: String,
    paths: Vec<String>,
}

pub struct Core {
    queue: Mutex<queue::Queue>,
    manager_host: Mutex<Option<Client<FileEvent>>>,
    pending_opens: Mutex<Vec<(Vec<String>, bool)>>,
    clipboard: Mutex<Clipboard>,
    undo: Arc<Mutex<ops::UndoStack>>,
    jobs: Arc<ops::JobManager>,
    watch_tx: mpsc::UnboundedSender<WatchCmd>,
    /// the newest listing and the newest batch of thumbnails asked for by each list (client, pane)
    browses: Newest,
    thumbs: Newest,
    /// property requests somebody still waits for
    props_wanted: Arc<Mutex<std::collections::HashSet<u64>>>,
    thumb_sem: Arc<Semaphore>,
    shelf: shelf::Shelf,
    /// what waits for the password of an archive
    locked: Mutex<Vec<(PathBuf, Client<FileEvent>, FileCommand)>>,
}

#[derive(Default)]
struct Newest(Mutex<HashMap<(u64, String), Arc<AtomicU64>>>);

impl Newest {
    /// a new request: the older ones of the same list see that the number is no longer theirs
    fn next(&self, client: u64, pane: &str) -> (Arc<AtomicU64>, u64) {
        let n = self.0.lock().unwrap().entry((client, pane.to_string())).or_default().clone();
        let mine = n.fetch_add(1, Ordering::Relaxed) + 1;
        (n, mine)
    }
    fn gone(&self, client: u64) {
        self.0.lock().unwrap().retain(|(c, _), n| {
            if *c == client {
                n.fetch_add(1, Ordering::Relaxed);
            }
            *c != client
        });
    }
}

impl Core {
    pub fn enqueue_oneshot(&self, inc: queue::IncomingRequest) -> (u64, tokio::sync::oneshot::Receiver<queue::PickOutcome>) {
        self.queue.lock().unwrap().enqueue_oneshot(inc)
    }

    pub fn cancel_id(&self, id: u64) {
        let mut q = self.queue.lock().unwrap();
        q.cancel_id(id);
        if !q.has_active() {
            let _ = self.watch_tx.send(WatchCmd::Set { key: "__picker__".into(), dir: String::new() });
        }
    }

    pub fn open_manager(&self, paths: Vec<String>, select: bool) {
        if let Some(host) = self.manager_host.lock().unwrap().clone() {
            host.send(FileEvent::ManagerOpen { paths, select });
        } else {
            self.pending_opens.lock().unwrap().push((paths, select));
        }
    }

    fn new(watch_tx: mpsc::UnboundedSender<WatchCmd>) -> Arc<Self> {
        Arc::new(Core {
            queue: Mutex::default(),
            manager_host: Mutex::default(),
            pending_opens: Mutex::default(),
            clipboard: Mutex::default(),
            undo: Arc::new(Mutex::default()),
            jobs: Arc::new(ops::JobManager::default()),
            watch_tx,
            browses: Newest::default(),
            thumbs: Newest::default(),
            props_wanted: Arc::default(),
            thumb_sem: Arc::new(Semaphore::new(3)),
            shelf: shelf::Shelf::load(),
            locked: Mutex::default(),
        })
    }

    fn require_shelf(&self, from: &Client<FileEvent>, what: &str) -> bool {
        let may = kvarts_ipc::grants::may(from.slot.as_deref(), shelf::PERMISSION);
        if !may {
            eprintln!("kvarts-filed: refused {what}: the package of slot {} did not declare \"{}\"", from.slot.as_deref().unwrap_or_default(), shelf::PERMISSION);
        }
        may
    }

    fn require_picker(&self, from: &Client<FileEvent>, what: &str) -> bool {
        if queue::may_host(from.slot.as_deref()) {
            true
        } else {
            eprintln!("kvarts-filed: refused {what} from slot {}", from.slot.as_deref().unwrap_or_default());
            false
        }
    }

    fn require_browse(&self, from: &Client<FileEvent>, what: &str) -> bool {
        if queue::may_browse(from.slot.as_deref()) {
            true
        } else {
            eprintln!("kvarts-filed: refused {what} from slot {}", from.slot.as_deref().unwrap_or_default());
            false
        }
    }

    fn require_manager(&self, from: &Client<FileEvent>, what: &str) -> bool {
        if queue::may_manage(from.slot.as_deref()) {
            true
        } else {
            eprintln!("kvarts-filed: refused {what} from slot {}", from.slot.as_deref().unwrap_or_default());
            false
        }
    }

    /// One step of Undo (`back`) or Redo
    fn step(self: &Arc<Self>, from: &Client<FileEvent>, seq: u64, back: bool) {
        let (client, core) = (from.clone(), self.clone());
        tokio::task::spawn_blocking(move || {
            let action = core.undo.lock().unwrap().pop(back);
            let done = action.is_some();
            let res = action.map(|a| ops::apply(&a)).unwrap_or_default();
            core.undo.lock().unwrap().applied(back, res.rest, res.reverse);
            core.notify_undo_state();
            client.send(FileEvent::OpResult { seq, ok: done && res.error.is_none(), path: String::new(), error: res.error.unwrap_or_default() });
        });
    }

    fn notify_undo_state(&self) {
        if let Some(host) = self.manager_host.lock().unwrap().clone() {
            host.send(self.undo.lock().unwrap().state_event());
        }
    }

    fn broadcast_places(&self, items: Vec<kvarts_proto::PlaceItem>) {
        if let Some(h) = self.queue.lock().unwrap().host() {
            h.send(FileEvent::Places { items: items.clone() });
        }
        if let Some(h) = self.manager_host.lock().unwrap().clone() {
            h.send(FileEvent::Places { items });
        }
    }

    fn notify_dir_changed(&self, dir: String) {
        if let Some(host) = self.queue.lock().unwrap().host() {
            host.send(FileEvent::DirChanged { dir: dir.clone() });
        }
        if let Some(host) = self.manager_host.lock().unwrap().clone() {
            host.send(FileEvent::DirChanged { dir });
        }
    }

    /// `cmd` cannot go on without the password of `archive`: ask for it and do it again then
    fn ask_password(&self, archive: PathBuf, wrong: bool, cmd: FileCommand, from: &Client<FileEvent>) {
        from.send(FileEvent::ArchiveLocked { path: archive.display().to_string(), wrong });
        self.locked.lock().unwrap().push((archive, from.clone(), cmd));
    }

    fn reports(self: &Arc<Self>, cmd: &FileCommand, from: &Client<FileEvent>) -> ops::Reports {
        let (core, client, cmd) = (self.clone(), from.clone(), cmd.clone());
        let locked = Box::new(move |archive, wrong| core.ask_password(archive, wrong, cmd, &client));
        ops::Reports { client: from.clone(), undo: self.undo.clone(), locked }
    }

    /// Commands about something in an archive. A program gets a copy taken out of it; whatever would change the
    /// archive is refused. Returns the command when it is an ordinary one.
    fn through_archive(self: &Arc<Self>, cmd: FileCommand, from: &Client<FileEvent>) -> Option<FileCommand> {
        use FileCommand as C;
        let into = |dir: &str| archive::split(&fs::expand_tilde(dir)).is_some();
        let any = |paths: &[String]| paths.iter().any(|p| archive::inside(p));
        let refused = || kvarts_config::i18n::tr("Files in an archive cannot be changed: extract them first");
        let refuse = |seq: u64| {
            from.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error: refused() });
            None
        };
        if !queue::may_manage(from.slot.as_deref()) {
            return Some(cmd);
        }
        match &cmd {
            C::OpenFile { path, .. } | C::OpenWith { path, .. } | C::OpenInApp { path, .. } | C::FileHash { path, .. } if archive::inside(path) => {
                let (core, client) = (self.clone(), from.clone());
                tokio::task::spawn_blocking(move || {
                    let mut real = cmd.clone();
                    let (C::OpenFile { seq, path, .. } | C::OpenWith { seq, path, .. } | C::OpenInApp { seq, path, .. } | C::FileHash { seq, path }) = &mut real else {
                        return;
                    };
                    match archive::real(path, archive::TO_OPEN) {
                        Ok(copy) => {
                            *path = copy;
                            core.handle(real, &client);
                        }
                        Err(archive::Fail::Locked { archive, wrong }) => core.ask_password(archive, wrong, cmd, &client),
                        Err(e) => {
                            let (seq, path, error) = (*seq, path.clone(), e.text());
                            client.send(match cmd {
                                C::FileHash { .. } => FileEvent::FileHashResult { seq, path, sha256: String::new(), md5: String::new(), error },
                                _ => FileEvent::OpResult { seq, ok: false, path, error },
                            });
                        }
                    }
                });
                None
            }
            C::Rename { seq, path, .. } | C::Chmod { seq, path, .. } if archive::inside(path) => refuse(*seq),
            C::Trash { seq, paths } | C::Delete { seq, paths } | C::SetTag { seq, paths, .. } | C::BatchRename { seq, paths, .. } | C::Duplicate { seq, paths } if any(paths) => refuse(*seq),
            C::Touch { seq, dir, .. } if into(dir) => refuse(*seq),
            C::MakeLink { seq, target, dest_dir } if into(dest_dir) || archive::inside(target) => refuse(*seq),
            C::Mkdir { seq, dir, .. } if into(dir) => {
                from.send(FileEvent::MkdirResult { seq: *seq, ok: false, path: String::new(), error: refused() });
                None
            }
            C::CopyMove { job_id, sources, dest_dir, .. } if into(dest_dir) || any(sources) => {
                if into(dest_dir) {
                    ops::refuse_job(from, job_id, dest_dir, refused());
                } else {
                    self.jobs.start_take(job_id.clone(), sources.clone(), dest_dir.clone(), self.reports(&cmd, from));
                }
                None
            }
            C::CompressJob { job_id, paths, dest_path: to, .. } | C::ConvertJob { job_id, paths, dest_dir: to, .. } if into(to) && archive::inside(to) || any(paths) => {
                ops::refuse_job(from, job_id, to, refused());
                None
            }
            C::ConvertJob { job_id, dest_dir, .. } | C::ExtractJob { job_id, dest_dir, .. } if into(dest_dir) => {
                ops::refuse_job(from, job_id, dest_dir, refused());
                None
            }
            C::Bookmark { path, .. } if into(path) => None,
            C::OpenTerminal { dir } if into(dir) => {
                let dir = archive::split(&fs::expand_tilde(dir)).and_then(|(f, _)| Some(f.parent()?.display().to_string())).unwrap_or_default();
                Some(C::OpenTerminal { dir })
            }
            _ => Some(cmd),
        }
    }

    fn handle(self: &Arc<Self>, cmd: FileCommand, from: &Client<FileEvent>) {
        let Some(cmd) = self.through_archive(cmd, from) else { return };
        match cmd {
            FileCommand::FileHost => {
                if self.require_picker(from, "file_host") {
                    self.queue.lock().unwrap().set_host(from.clone());
                }
            }
            FileCommand::ManagerHost => {
                if self.require_manager(from, "manager_host") {
                    *self.manager_host.lock().unwrap() = Some(from.clone());
                    // a restarted window process waits for nothing the old one asked
                    self.props_wanted.lock().unwrap().clear();
                    let pending: Vec<_> = self.pending_opens.lock().unwrap().drain(..).collect();
                    for (paths, select) in pending {
                        from.send(FileEvent::ManagerOpen { paths, select });
                    }
                    let cb = self.clipboard.lock().unwrap();
                    from.send(FileEvent::ClipboardState { op: cb.op.clone(), paths: cb.paths.clone() });
                    from.send(self.undo.lock().unwrap().state_event());
                    let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
                    from.send(FileEvent::Formats {
                        enter: list(archive::OPENED),
                        inside: list(archive::INSIDE),
                        pack: list(archive::PACK),
                        convert: convert::offers(&convert::table()),
                    });
                    self.locked.lock().unwrap().clear();
                }
            }
            FileCommand::OpenManager { paths, select } => {
                self.open_manager(paths, select);
            }
            FileCommand::PickFile { tag, mode, preset, multiple, title, accept_label, start, current_name, filters, current_filter, choices } => {
                let inc = queue::IncomingRequest {
                    mode,
                    preset,
                    multiple,
                    title,
                    accept_label,
                    start,
                    current_name,
                    filters,
                    current_filter,
                    choices,
                };
                self.queue.lock().unwrap().enqueue_socket(from.clone(), tag, inc);
            }
            FileCommand::PickFileCancel { tag } => {
                let mut q = self.queue.lock().unwrap();
                q.cancel_socket(from.id, &tag);
                if !q.has_active() {
                    let _ = self.watch_tx.send(WatchCmd::Set { key: "__picker__".into(), dir: String::new() });
                }
            }
            FileCommand::FileAnswer { id, paths, state, current_filter, choices } => {
                let mut q = self.queue.lock().unwrap();
                q.answer(from.id, id, paths, state, current_filter, choices);
                if !q.has_active() {
                    let _ = self.watch_tx.send(WatchCmd::Set { key: "__picker__".into(), dir: String::new() });
                }
            }
            FileCommand::Browse { seq, dir, query, filter, only_dirs, show_hidden, sort, sort_desc, dirs_first, watch, recursive, archives, narrow, pane } => {
                if !self.require_browse(from, "browse") {
                    return;
                }
                let archives = archives && queue::may_manage(from.slot.as_deref());
                let (core, client) = (self.clone(), from.clone());
                let watch_tx = self.watch_tx.clone();
                let (cancel_flag, my_gen) = self.browses.next(from.id, &pane);
                let args = fs::BrowseArgs { dir, query, filter, only_dirs, show_hidden, sort, sort_desc, dirs_first, recursive, archives, narrow };
                tokio::task::spawn_blocking(move || {
                    let listing = |out: fs::BrowseOut| FileEvent::DirListing {
                        seq,
                        dir: out.dir,
                        select: out.select,
                        entries: out.entries,
                        total: out.total,
                        truncated: out.truncated,
                        partial: out.partial,
                        error: out.error,
                        protected: out.protected,
                        beside: archive::split(std::path::Path::new(&out.archive)).and_then(|(f, _)| Some(f.parent()?.display().to_string())).unwrap_or_default(),
                        archive: out.archive,
                    };
                    let mut out = fs::browse_cancelable(&args, Some((&cancel_flag, my_gen)), &mut |part| client.send(listing(part)));
                    if out.aborted {
                        return;
                    }
                    if watch && out.error.is_empty() {
                        let _ = watch_tx.send(WatchCmd::Set { key: "__picker__".into(), dir: out.dir.clone() });
                    }
                    if let Some((archive, wrong)) = out.locked.take() {
                        let fs::BrowseArgs { dir, query, filter, only_dirs, show_hidden, sort, sort_desc, dirs_first, recursive, archives, narrow } = args;
                        let again = FileCommand::Browse { seq, dir, query, filter, only_dirs, show_hidden, sort, sort_desc, dirs_first, watch, recursive, archives, narrow, pane };
                        core.ask_password(archive, wrong, again, &client);
                    }
                    client.send(listing(out));
                });
            }
            FileCommand::Watch { key, dir } => {
                if !self.require_browse(from, "watch") {
                    return;
                }
                if dir.is_empty() {
                    // the list is closed: nobody waits for its search
                    self.browses.next(from.id, &key);
                }
                let scoped = format!("c{}:{key}", from.id);
                let _ = self.watch_tx.send(WatchCmd::Set { key: scoped, dir });
            }
            FileCommand::Places => {
                if !self.require_browse(from, "places") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    client.send(FileEvent::Places { items: fs::places() });
                });
            }
            FileCommand::Bookmark { path, add } => {
                if !self.require_browse(from, "bookmark") {
                    return;
                }
                let core = self.clone();
                tokio::task::spawn_blocking(move || {
                    fs::update_bookmark(&path, add);
                    core.broadcast_places(fs::places());
                });
            }
            FileCommand::PlacesOrder { paths } => {
                if !self.require_browse(from, "places_order") {
                    return;
                }
                let core = self.clone();
                tokio::task::spawn_blocking(move || {
                    fs::save_places_order(&paths);
                    core.broadcast_places(fs::places());
                });
            }
            FileCommand::Mkdir { seq, dir, name } => {
                if !self.require_browse(from, "mkdir") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                let is_mgr = queue::may_manage(from.slot.as_deref());
                tokio::task::spawn_blocking(move || match fs::mkdir(&dir, &name) {
                    Ok(path) => {
                        if is_mgr {
                            core.undo.lock().unwrap().push(ops::UndoAction::mkdir(&path));
                            core.notify_undo_state();
                        }
                        client.send(FileEvent::MkdirResult { seq, ok: true, path, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::MkdirResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::Inspect { seq, path } => {
                if !self.require_browse(from, "inspect") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let m = match archive::at(&path, false, &mut |_, _| false) {
                        Some(Ok(at)) if !at.inner.is_empty() => archive::inspect(&at, &path),
                        _ => meta::inspect(&path),
                    };
                    client.send(FileEvent::Meta { seq, meta: Box::new(m) });
                });
            }
            FileCommand::Thumbs { seq, paths, size, video, pane } => {
                if !self.require_browse(from, "thumbs") {
                    return;
                }
                // a single picture (the preview beside the list) neither stops the list's batch nor is stopped by one
                let (newest, mine) = if paths.len() == 1 { Default::default() } else { self.thumbs.next(from.id, &pane) };
                let sz = thumbs::ThumbSize::parse(&size);
                for path in paths.into_iter().take(MAX_THUMBS_BATCH) {
                    let (core, newest) = (self.clone(), newest.clone());
                    let client = from.clone();
                    tokio::spawn(async move {
                        let Ok(_permit) = core.thumb_sem.clone().acquire_owned().await else { return };
                        if newest.load(Ordering::Relaxed) != mine {
                            return;
                        }
                        let p = PathBuf::from(&path);
                        let res = tokio::task::spawn_blocking(move || thumbs::generate(&p, sz, video)).await.ok().flatten();
                        // it is made: even if the list has moved on, it keeps the picture for later
                        if let Some(thumb) = res {
                            client.send(FileEvent::ThumbReady { seq, path, thumb });
                        }
                    });
                }
            }
            FileCommand::Peek { seq, paths, video, pane } => {
                if !self.require_browse(from, "peek") {
                    return;
                }
                let (newest, mine) = self.thumbs.next(from.id, &format!("{pane}/peek"));
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    peek::all(paths, video, |items| {
                        let wanted = newest.load(Ordering::Relaxed) == mine;
                        if wanted && !items.is_empty() {
                            client.send(FileEvent::Peek { seq, items });
                        }
                        wanted
                    })
                });
            }
            FileCommand::Preview { seq, path } => {
                if !self.require_browse(from, "preview") {
                    return;
                }
                let (core, client) = (self.clone(), from.clone());
                tokio::spawn(async move {
                    let Ok(_permit) = core.thumb_sem.clone().acquire_owned().await else { return };
                    let p = PathBuf::from(&path);
                    let thumb = tokio::task::spawn_blocking(move || thumbs::generate(&p, thumbs::ThumbSize::XLarge, true)).await.ok().flatten();
                    client.send(FileEvent::ThumbReady { seq, path, thumb: thumb.unwrap_or_default() });
                });
            }
            FileCommand::Act { seq, what, paths } => {
                if self.require_manager(from, "act") {
                    from.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() });
                    act::run(self, what, paths);
                }
            }
            FileCommand::ShelfWatch => {
                if self.require_shelf(from, "shelf_watch") {
                    self.shelf_watch(from);
                }
            }
            FileCommand::ShelfAdd { paths, text, show } => {
                if self.require_shelf(from, "shelf_add") {
                    self.shelf_add(paths, text, show, Some(from.clone()));
                }
            }
            FileCommand::ShelfRemove { ids, stay } => {
                if self.require_shelf(from, "shelf_remove") {
                    self.shelf_remove(&ids, stay);
                }
            }
            FileCommand::ShelfUndo => {
                if self.require_shelf(from, "shelf_undo") {
                    self.shelf_undo();
                }
            }
            FileCommand::ShelfPin { ids, pinned } => {
                if self.require_shelf(from, "shelf_pin") {
                    self.shelf_pin(&ids, pinned);
                }
            }
            FileCommand::ShelfAct { ids, what } => {
                if self.require_shelf(from, "shelf_act") {
                    self.shelf_act(&ids, what);
                }
            }
            FileCommand::ShelfShow { open, x, y, output } => {
                if self.require_shelf(from, "shelf_show") {
                    self.shelf_show(open, (!output.is_empty()).then_some((x, y, output)));
                }
            }
            FileCommand::ShelfPlace { view } => {
                if self.require_shelf(from, "shelf_place") {
                    self.shelf_place(view);
                }
            }
            FileCommand::Stat { seq, path } => {
                if !self.require_browse(from, "stat") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let (exists, is_dir, writable_parent) = match archive::at(&path, false, &mut |_, _| false) {
                        Some(Ok(at)) if !at.inner.is_empty() => (at.index.get(&at.inner).is_some(), at.index.is_dir(&at.inner), false),
                        _ => fs::stat_path(&path),
                    };
                    client.send(FileEvent::StatResult { seq, path, exists, is_dir, writable_parent });
                });
            }
            FileCommand::DiskFree { seq, path } => {
                if !self.require_browse(from, "disk_free") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let on_disk = archive::split(&fs::expand_tilde(&path)).map(|(f, _)| f.display().to_string());
                    let (free, total) = fs::disk_free(on_disk.as_deref().unwrap_or(&path));
                    client.send(FileEvent::DiskFreeResult { seq, path, free, total });
                });
            }
            FileCommand::SetTag { seq, paths, tag, on } => {
                if !self.require_manager(from, "set_tag") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let error = marks::set_tag(&paths, &tag, on).err().unwrap_or_default();
                    client.send(FileEvent::OpResult { seq, ok: error.is_empty(), path: String::new(), error });
                });
            }
            FileCommand::ClearRecent { seq } => {
                if !self.require_manager(from, "clear_recent") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    marks::clear_recent();
                    client.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() });
                });
            }
            FileCommand::OpenFile { seq, path, recent } => {
                if !self.require_manager(from, "open_file") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::open_file(&path) {
                    Ok(()) => {
                        if recent {
                            marks::opened(&path);
                        }
                        client.send(FileEvent::OpResult { seq, ok: true, path, error: String::new() })
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path, error }),
                });
            }
            FileCommand::OpenTerminal { dir } => {
                if !self.require_manager(from, "open_terminal") {
                    return;
                }
                tokio::task::spawn_blocking(move || ops::open_terminal(&dir));
            }
            FileCommand::Rename { seq, path, new_name } => {
                if !self.require_manager(from, "rename") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match ops::rename(&path, &new_name) {
                    Ok(new_path) => {
                        if new_path != path {
                            core.undo.lock().unwrap().push(ops::UndoAction::rename(&path, &new_path));
                            core.notify_undo_state();
                        }
                        client.send(FileEvent::OpResult { seq, ok: true, path: new_path, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path, error }),
                });
            }
            FileCommand::Trash { seq, paths } => {
                if !self.require_manager(from, "trash") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || {
                    let (moved, error) = trash::trash(&paths);
                    if !moved.is_empty() {
                        core.undo.lock().unwrap().push(ops::UndoAction::trash(moved));
                        core.notify_undo_state();
                    }
                    client.send(FileEvent::OpResult { seq, ok: error.is_none(), path: String::new(), error: error.unwrap_or_default() });
                });
            }
            FileCommand::RestoreTrash { seq, names } => {
                if !self.require_manager(from, "restore_trash") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let (_, error) = trash::restore(&names);
                    client.send(FileEvent::OpResult { seq, ok: error.is_none(), path: String::new(), error: error.unwrap_or_default() });
                });
            }
            FileCommand::EmptyTrash { seq } => {
                if !self.require_manager(from, "empty_trash") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match trash::empty() {
                    Ok(()) => client.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() }),
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::Delete { seq, paths } => {
                if !self.require_manager(from, "delete") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::delete_permanent(&paths) {
                    Ok(()) => client.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() }),
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::CopyMove { job_id, op, sources, dest_dir } => {
                if !self.require_manager(from, "copy_move") {
                    return;
                }
                if op == "move" {
                    let mut cb = self.clipboard.lock().unwrap();
                    // other files, dragged meanwhile, leave the cut ones waiting
                    if cb.op == "cut" && sources.iter().all(|s| cb.paths.contains(s)) {
                        cb.op.clear();
                        cb.paths.clear();
                        from.send(FileEvent::ClipboardState { op: String::new(), paths: Vec::new() });
                    }
                }
                self.jobs.start(job_id, op, sources, dest_dir, from.clone(), self.undo.clone());
            }
            FileCommand::JobCancel { job_id } => {
                if !self.require_manager(from, "job_cancel") {
                    return;
                }
                self.jobs.cancel(&job_id);
            }
            FileCommand::JobPause { job_id } => {
                if !self.require_manager(from, "job_pause") {
                    return;
                }
                self.jobs.pause(&job_id);
            }
            FileCommand::JobResume { job_id } => {
                if !self.require_manager(from, "job_resume") {
                    return;
                }
                self.jobs.resume(&job_id);
            }
            FileCommand::JobResolve { job_id, action, apply_all, new_name } => {
                if !self.require_manager(from, "job_resolve") {
                    return;
                }
                self.jobs.resolve(&job_id, ops::ConflictAnswer { action, apply_all, new_name });
            }
            FileCommand::ClipboardSet { op, paths } => {
                if !self.require_manager(from, "clipboard_set") {
                    return;
                }
                // nothing can be cut out of an archive
                let packed = paths.iter().any(|p| archive::inside(p));
                let op = if packed && op == "cut" { "copy".to_string() } else { op };
                {
                    let mut cb = self.clipboard.lock().unwrap();
                    cb.op = op.clone();
                    cb.paths = paths.clone();
                }
                from.send(FileEvent::ClipboardState { op: op.clone(), paths: paths.clone() });
                tokio::task::spawn_blocking(move || {
                    // other programs get copies; without the password or when it is too much, only the manager can paste
                    let paths = if packed { archive::real_all(&paths, archive::TO_COPY).unwrap_or_default() } else { paths };
                    ops::sync_wayland_clipboard(&op, &paths);
                });
            }
            FileCommand::ClipboardGet => {
                if !self.require_manager(from, "clipboard_get") {
                    return;
                }
                let cb = self.clipboard.lock().unwrap();
                from.send(FileEvent::ClipboardState { op: cb.op.clone(), paths: cb.paths.clone() });
            }
            FileCommand::Props { seq, path } => {
                if !self.require_manager(from, "props") {
                    return;
                }
                let client = from.clone();
                let wanted = self.props_wanted.clone();
                wanted.lock().unwrap().insert(seq);
                tokio::task::spawn_blocking(move || {
                    if let Some(Ok(at)) = archive::at(&path, false, &mut |_, _| false).filter(|_| archive::inside(&path)) {
                        let (props, error) = archive::props(&at, &path).map_or_else(|e| (Default::default(), e.text()), |p| (p, String::new()));
                        client.send(FileEvent::PropsResult { seq, props: Box::new(props), error });
                        wanted.lock().unwrap().remove(&seq);
                        return;
                    }
                    let result = ops::props_of(&path, |p| {
                        let go = wanted.lock().unwrap().contains(&seq);
                        if go {
                            client.send(FileEvent::PropsResult { seq, props: Box::new(p.clone()), error: String::new() });
                        }
                        go
                    });
                    if let Err(error) = result {
                        client.send(FileEvent::PropsResult { seq, props: Box::default(), error });
                    }
                    wanted.lock().unwrap().remove(&seq);
                });
            }
            FileCommand::PropsStop { seq } => {
                if self.require_manager(from, "props_stop") {
                    self.props_wanted.lock().unwrap().remove(&seq);
                }
            }
            FileCommand::Chmod { seq, path, mode } => {
                if !self.require_manager(from, "chmod") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::chmod(&path, mode) {
                    Ok(p) => client.send(FileEvent::OpResult { seq, ok: true, path: p, error: String::new() }),
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path, error }),
                });
            }
            FileCommand::OpenWithList { seq, path } => {
                if !self.require_manager(from, "open_with_list") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let (mime, apps) = ops::open_with_list(&path);
                    client.send(FileEvent::OpenWithApps { seq, path, mime, apps });
                });
            }
            FileCommand::OpenWith { seq, path, desktop_id, set_default } => {
                if !self.require_manager(from, "open_with") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::open_with(&path, &desktop_id, set_default) {
                    Ok(()) => client.send(FileEvent::OpResult { seq, ok: true, path, error: String::new() }),
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path, error }),
                });
            }
            FileCommand::Undo { seq } => {
                if self.require_manager(from, "undo") {
                    self.step(from, seq, true);
                }
            }
            FileCommand::Redo { seq } => {
                if self.require_manager(from, "redo") {
                    self.step(from, seq, false);
                }
            }
            FileCommand::Mount { seq, device } => {
                if !self.require_manager(from, "mount") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match udisks::mount(&device) {
                    Ok(mp) => {
                        core.broadcast_places(fs::places());
                        client.send(FileEvent::OpResult { seq, ok: true, path: mp, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::Unmount { seq, device, eject } => {
                if !self.require_manager(from, "unmount") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match udisks::unmount(&device, eject) {
                    Ok(()) => {
                        core.broadcast_places(fs::places());
                        client.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::Touch { seq, dir, name } => {
                if !self.require_manager(from, "touch") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match ops::touch(&dir, &name) {
                    Ok(path) => {
                        core.undo.lock().unwrap().push(ops::UndoAction::made("New file", &path));
                        core.notify_undo_state();
                        client.send(FileEvent::OpResult { seq, ok: true, path, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::BatchRename { seq, paths, find, replace, template, start, digits, dry } => {
                if !self.require_manager(from, "batch_rename") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                let how = ops::Renaming { find, replace, template, start, digits };
                if dry {
                    tokio::task::spawn_blocking(move || {
                        let (names, error) = ops::batch_names(&paths, &how);
                        client.send(FileEvent::BatchNames { seq, names, error: error.unwrap_or_default() });
                    });
                    return;
                }
                tokio::task::spawn_blocking(move || match ops::batch_rename(&paths, &how) {
                    Ok(done) => {
                        if !done.is_empty() {
                            core.undo.lock().unwrap().push(ops::UndoAction::renamed(done));
                            core.notify_undo_state();
                        }
                        client.send(FileEvent::OpResult { seq, ok: true, path: String::new(), error: String::new() })
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::CopyText { text } => {
                if !self.require_manager(from, "copy_text") {
                    return;
                }
                tokio::task::spawn_blocking(move || ops::copy_plain_text(&text));
            }
            FileCommand::Duplicate { seq, paths } => {
                if !self.require_manager(from, "duplicate") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match ops::duplicate(&paths) {
                    Ok(created) => {
                        let first = created.first().cloned().unwrap_or_default();
                        if !created.is_empty() {
                            core.undo.lock().unwrap().push(ops::UndoAction::copied(created));
                            core.notify_undo_state();
                        }
                        client.send(FileEvent::OpResult { seq, ok: true, path: first, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::MakeLink { seq, target, dest_dir } => {
                if !self.require_manager(from, "make_link") {
                    return;
                }
                let client = from.clone();
                let core = self.clone();
                tokio::task::spawn_blocking(move || match ops::make_link(&target, &dest_dir) {
                    Ok(path) => {
                        core.undo.lock().unwrap().push(ops::UndoAction::made("Make a link", &path));
                        core.notify_undo_state();
                        client.send(FileEvent::OpResult { seq, ok: true, path, error: String::new() });
                    }
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path: String::new(), error }),
                });
            }
            FileCommand::ContextApps { seq } => {
                if !self.require_manager(from, "context_apps") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    client.send(FileEvent::ContextAppsResult { seq, apps: ops::context_apps() });
                });
            }
            FileCommand::OpenInApp { seq, app_id, path } => {
                if !self.require_manager(from, "open_in_app") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::open_in_app(&app_id, &path) {
                    Ok(()) => client.send(FileEvent::OpResult { seq, ok: true, path, error: String::new() }),
                    Err(error) => client.send(FileEvent::OpResult { seq, ok: false, path, error }),
                });
            }
            FileCommand::ExtractJob { .. } | FileCommand::CompressJob { .. } | FileCommand::ConvertJob { .. } => {
                if !self.require_manager(from, "file job") {
                    return;
                }
                let to = self.reports(&cmd, from);
                match cmd {
                    FileCommand::ExtractJob { job_id, path, dest_dir, into_subdir } => self.jobs.start_extract(job_id, path, dest_dir, into_subdir, to),
                    FileCommand::CompressJob { job_id, paths, dest_path, format } => self.jobs.start_compress(job_id, paths, dest_path, format, to),
                    FileCommand::ConvertJob { job_id, paths, to: format, dest_dir } => self.jobs.start_convert(job_id, paths, format, dest_dir, to),
                    _ => {}
                }
            }
            FileCommand::ArchivePassword { path, password } => {
                if !self.require_manager(from, "archive_password") {
                    return;
                }
                let file = PathBuf::from(path);
                let mut all = self.locked.lock().unwrap();
                let (waiting, rest) = std::mem::take(&mut *all).into_iter().partition(|(f, _, _)| *f == file);
                *all = rest;
                drop(all);
                if password.is_empty() {
                    return;
                }
                archive::set_password(&file, Some(password));
                let waiting: Vec<(PathBuf, Client<FileEvent>, FileCommand)> = waiting;
                for (_, client, cmd) in waiting {
                    self.handle(cmd, &client);
                }
            }
            FileCommand::ListSubdirs { seq, dir } => {
                if !self.require_browse(from, "list_subdirs") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || {
                    let subdirs = match archive::at(&dir, true, &mut |_, _| false) {
                        Some(at) => at.map(|at| archive::subdirs(&at)).unwrap_or_default(),
                        None => fs::list_subdirs(&dir),
                    };
                    client.send(FileEvent::SubdirsResult { seq, dir, subdirs });
                });
            }
            FileCommand::FileHash { seq, path } => {
                if !self.require_manager(from, "file_hash") {
                    return;
                }
                let client = from.clone();
                tokio::task::spawn_blocking(move || match ops::file_hash(&path) {
                    Ok((sha256, md5)) => client.send(FileEvent::FileHashResult { seq, path, sha256, md5, error: String::new() }),
                    Err(error) => client.send(FileEvent::FileHashResult { seq, path, sha256: String::new(), md5: String::new(), error }),
                });
            }
        }
    }

    fn gone(&self, id: u64) {
        self.shelf.gone(id);
        self.browses.gone(id);
        self.thumbs.gone(id);
        let mut q = self.queue.lock().unwrap();
        q.gone(id);
        if !q.has_active() {
            let _ = self.watch_tx.send(WatchCmd::Set { key: "__picker__".into(), dir: String::new() });
        }
        let mut mgr = self.manager_host.lock().unwrap();
        if mgr.as_ref().is_some_and(|h| h.id == id) {
            *mgr = None;
        }
        let _ = self.watch_tx.send(WatchCmd::ClearPrefix(format!("c{id}:")));
    }
}

struct WatchFd(fs::DirWatch);

impl AsRawFd for WatchFd {
    fn as_raw_fd(&self) -> RawFd {
        self.0.raw_fd()
    }
}

impl AsFd for WatchFd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(self.0.raw_fd()) }
    }
}

async fn watch_loop(core: Arc<Core>, mut rx: mpsc::UnboundedReceiver<WatchCmd>) {
    let Some(watch) = fs::DirWatch::new() else {
        while rx.recv().await.is_some() {}
        return;
    };
    // SAFETY: WatchFd exclusively owns the inotify fd and closes it only on Drop (after AsyncFd deregisters).
    let Ok(mut afd) = (unsafe { tokio::io::unix::AsyncFd::register(WatchFd(watch)) }) else {
        while rx.recv().await.is_some() {}
        return;
    };
    loop {
        tokio::select! {
            cmd = rx.recv() => {
                match cmd {
                    Some(WatchCmd::Set { key, dir }) => afd.get_mut().0.set_watch(&key, &dir),
                    Some(WatchCmd::ClearPrefix(prefix)) => afd.get_mut().0.remove_prefix(&prefix),
                    None => return,
                }
            }
            ready = afd.readable() => {
                let Ok(mut guard) = ready else { return };
                let mut changed: std::collections::HashSet<String> = afd.get_ref().0.drain_changed().into_iter().collect();
                guard.clear_ready();
                if !changed.is_empty() {
                    // Debounce bursts of file writes / copies
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    changed.extend(afd.get_ref().0.drain_changed());
                    for dir in changed {
                        core.notify_dir_changed(dir);
                    }
                }
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    kvarts_ipc::ensure_free("files")?;
    // only now: a second start must not take the unpacked files from the daemon that runs
    archive::forget_cache();
    kvarts_config::i18n::set_lang(&kvarts_config::i18n::ui_lang(None));
    let (watch_tx, watch_rx) = mpsc::unbounded_channel();
    let core = Core::new(watch_tx);
    tokio::spawn(watch_loop(core.clone(), watch_rx));

    let (events, _) = broadcast::channel::<FileEvent>(16);
    let snapshot: kvarts_ipc::Snapshot<FileEvent> = Arc::new(|| FileEvent::Snapshot {});
    let on_cmd: kvarts_ipc::OnCommandFrom<FileCommand, FileEvent> = {
        let c = core.clone();
        Arc::new(move |cmd, from| c.handle(cmd, from))
    };
    let on_gone: kvarts_ipc::OnGone = {
        let c = core.clone();
        Arc::new(move |id| c.gone(id))
    };

    // Keep session D-Bus portal and FileManager1 backends alive for the lifetime of the daemon
    let _portal_conn = match portal::serve(core.clone()).await {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("kvarts-filed: XDG Portal FileChooser unavailable: {e:#}");
            None
        }
    };
    let _fm1_conn = match fm1::serve(core.clone()).await {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("kvarts-filed: org.freedesktop.FileManager1 unavailable: {e:#}");
            None
        }
    };

    tokio::select! {
        r = kvarts_ipc::serve_clients("files", events, snapshot, on_cmd, on_gone) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn panel_slot_is_refused_browse_but_file_picker_is_allowed() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let core = Core::new(tx);

        let (panel, mut prx) = Client::test(10, Some("panel"));
        core.handle(
            FileCommand::Browse {
                seq: 1,
                dir: "/tmp".into(),
                query: String::new(),
                filter: None,
                only_dirs: false,
                show_hidden: false,
                sort: "name".into(),
                sort_desc: false,
                dirs_first: true,
                watch: false,
                recursive: false,
                archives: false,
                narrow: Default::default(),
                pane: String::new(),
            },
            &panel,
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(prx.try_recv().is_err(), "panel slot must never receive directory listings");

        let (host, mut hrx) = Client::test(11, Some("file-picker"));
        core.handle(
            FileCommand::Browse {
                seq: 2,
                dir: "/tmp".into(),
                query: String::new(),
                filter: None,
                only_dirs: false,
                show_hidden: false,
                sort: "name".into(),
                sort_desc: false,
                dirs_first: true,
                watch: false,
                recursive: false,
                archives: false,
                narrow: Default::default(),
                pane: String::new(),
            },
            &host,
        );
        let ev = tokio::time::timeout(Duration::from_secs(2), hrx.recv()).await.unwrap().unwrap();
        assert!(matches!(ev, FileEvent::DirListing { seq: 2, error, .. } if error.is_empty()));
    }

    #[test]
    fn a_new_request_stops_only_its_own_list() {
        let n = Newest::default();
        let ((a, mine_a), (b, mine_b)) = (n.next(1, "left"), n.next(1, "right"));
        n.next(1, "left");
        n.next(2, "right");
        assert_ne!(a.load(Ordering::Relaxed), mine_a);
        assert_eq!(b.load(Ordering::Relaxed), mine_b);
        n.gone(1);
        assert_ne!(b.load(Ordering::Relaxed), mine_b, "nobody waits for it any more");
        assert_eq!(n.0.lock().unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn file_picker_cannot_delete_but_file_manager_can_host() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let core = Core::new(tx);

        let (picker, mut prx) = Client::test(20, Some("file-picker"));
        core.handle(FileCommand::Delete { seq: 1, paths: vec!["/tmp/does-not-exist-kvarts".into()] }, &picker);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(prx.try_recv().is_err(), "file-picker slot must never be allowed to delete files");

        let (mgr, mut mrx) = Client::test(21, Some("file-manager"));
        core.handle(FileCommand::ManagerHost, &mgr);
        let ev = tokio::time::timeout(Duration::from_secs(2), mrx.recv()).await.unwrap().unwrap();
        assert!(matches!(ev, FileEvent::ClipboardState { .. }));
        let ev = tokio::time::timeout(Duration::from_secs(2), mrx.recv()).await.unwrap().unwrap();
        assert!(matches!(ev, FileEvent::UndoState { can_undo: false, can_redo: false, .. }));
        let ev = tokio::time::timeout(Duration::from_secs(2), mrx.recv()).await.unwrap().unwrap();
        assert!(matches!(ev, FileEvent::Formats { enter, .. } if enter.iter().any(|e| e == "zip")));

        core.handle(FileCommand::OpenManager { paths: vec!["/tmp".into()], select: false }, &picker);
        let ev = tokio::time::timeout(Duration::from_secs(2), mrx.recv()).await.unwrap().unwrap();
        assert!(matches!(ev, FileEvent::ManagerOpen { paths, select: false } if paths == vec!["/tmp".to_string()]));
    }
}
