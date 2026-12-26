//! Request queue, preset defaults, and strict answer validation for `kvarts-filed`.
//!
//! Supports both Unix socket clients (`Owner::Socket`) and in-process async callers
//! (`Owner::Oneshot`, used by the XDG Desktop Portal backend).
use kvarts_config::i18n::tr;
use kvarts_ipc::Client;
use kvarts_proto::{FileChoice, FileEvent, FileFilter, FileMode, FileRequest, PickState};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
};
use tokio::sync::oneshot;

const TITLE_MAX: usize = 160;
const PATH_MAX: usize = 4096;

#[derive(Debug, Clone)]
pub struct PickOutcome {
    pub state: PickState,
    pub paths: Vec<String>,
    pub current_filter: String,
    pub choices: HashMap<String, String>,
}

pub struct IncomingRequest {
    pub mode: FileMode,
    pub preset: String,
    pub multiple: bool,
    pub title: String,
    pub accept_label: String,
    pub start: String,
    pub current_name: String,
    pub filters: Vec<FileFilter>,
    pub current_filter: String,
    pub choices: Vec<FileChoice>,
}

enum Owner {
    Socket { client: Client<FileEvent>, tag: String },
    Oneshot { tx: oneshot::Sender<PickOutcome> },
}

impl Owner {
    fn finish(self, out: PickOutcome) {
        match self {
            Owner::Socket { client, tag } => {
                let first = out.paths.first().cloned().unwrap_or_default();
                client.send(FileEvent::FilePicked {
                    tag,
                    path: first,
                    paths: out.paths,
                    state: out.state,
                    current_filter: out.current_filter,
                    choices: out.choices,
                });
            }
            Owner::Oneshot { tx } => {
                let _ = tx.send(out);
            }
        }
    }

    fn is_socket(&self, client_id: u64, tag: Option<&str>) -> bool {
        match self {
            Owner::Socket { client, tag: t } => client.id == client_id && tag.is_none_or(|want| want == t),
            Owner::Oneshot { .. } => false,
        }
    }
}

struct Entry {
    request: FileRequest,
    owner: Owner,
}

#[derive(Default)]
pub struct Queue {
    next_id: u64,
    host: Option<Client<FileEvent>>,
    active: Option<Entry>,
    waiting: VecDeque<Entry>,
}

/// Only the `file-picker` slot process (or `aux` / `"all"` / non-slot dev process) may act as file-picker UI host.
pub fn may_host(slot: Option<&str>) -> bool {
    slot.is_none_or(|s| s.split(',').any(|s| matches!(s, "file-picker" | "aux" | "all")))
}

/// Only the `file-manager` slot process (or `aux` / `"all"` / non-slot dev process) may act as file-manager UI host.
pub fn may_manage(slot: Option<&str>) -> bool {
    slot.is_none_or(|s| s.split(',').any(|s| matches!(s, "file-manager" | "aux" | "all")))
}

/// Both `file-picker` and `file-manager` may browse directories, places, thumbnails, and metadata.
pub fn may_browse(slot: Option<&str>) -> bool {
    may_host(slot) || may_manage(slot)
}

pub fn normalize_preset(mode: FileMode, preset: &str) -> (FileMode, String) {
    let p = preset.trim().to_ascii_lowercase();
    if p == "folder" || mode == FileMode::Folder {
        return (FileMode::Folder, "folder".into());
    }
    let clean = match p.as_str() {
        "image" | "video" | "audio" | "media" | "archive" | "file" => p,
        _ => "file".into(),
    };
    (mode, clean)
}

pub fn default_title(mode: FileMode, preset: &str) -> String {
    match mode {
        FileMode::Save => tr("Save file"),
        FileMode::Folder => tr("Choose a folder"),
        FileMode::Open => match preset {
            "image" => tr("Choose a picture"),
            "video" => tr("Choose a video"),
            "audio" => tr("Choose audio"),
            "media" => tr("Choose media"),
            "archive" => tr("Choose a package (archive or file)"),
            _ => tr("Choose a file"),
        },
    }
}

pub fn default_accept_label(mode: FileMode) -> String {
    match mode {
        FileMode::Save => tr("Save"),
        FileMode::Folder => tr("Select folder"),
        FileMode::Open => tr("Open"),
    }
}

pub fn default_filters(preset: &str) -> Vec<FileFilter> {
    let all = FileFilter { id: "all".into(), label: tr("All files"), patterns: vec!["*".into()], mimes: vec![] };
    match preset {
        "image" => vec![
            FileFilter {
                id: "image".into(),
                label: tr("Images"),
                patterns: vec!["*.png", "*.jpg", "*.jpeg", "*.webp", "*.svg", "*.bmp", "*.gif", "*.avif", "*.jxl", "*.ico"].into_iter().map(str::to_string).collect(),
                mimes: vec!["image/*".into()],
            },
            all,
        ],
        "video" => vec![
            FileFilter {
                id: "video".into(),
                label: tr("Videos"),
                patterns: vec!["*.mp4", "*.mkv", "*.webm", "*.mov", "*.avi", "*.m4v", "*.ogv", "*.flv", "*.wmv", "*.ts"].into_iter().map(str::to_string).collect(),
                mimes: vec!["video/*".into()],
            },
            all,
        ],
        "audio" => vec![
            FileFilter {
                id: "audio".into(),
                label: tr("Audio"),
                patterns: vec!["*.mp3", "*.flac", "*.ogg", "*.oga", "*.opus", "*.wav", "*.m4a", "*.aac", "*.wma"].into_iter().map(str::to_string).collect(),
                mimes: vec!["audio/*".into()],
            },
            all,
        ],
        "media" => vec![
            FileFilter {
                id: "media".into(),
                label: tr("Media"),
                patterns: vec!["*.png", "*.jpg", "*.jpeg", "*.webp", "*.svg", "*.gif", "*.mp4", "*.mkv", "*.webm", "*.mov", "*.mp3", "*.flac", "*.ogg", "*.opus", "*.wav"]
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
                mimes: vec!["image/*".into(), "video/*".into(), "audio/*".into()],
            },
            all,
        ],
        "archive" => vec![
            FileFilter {
                id: "archive".into(),
                label: tr("Packages"),
                patterns: vec!["*.zip", "*.gz", "*.tgz", "*.xz", "*.txz", "*.bz2", "*.zst", "*.7z", "*.tar", "*.colors", "*.toml"]
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
                mimes: vec![],
            },
            all,
        ],
        _ => vec![all],
    }
}

pub fn resolve_start_dir(mode: FileMode, preset: &str, start: &str) -> String {
    let raw = start.trim();
    if !raw.is_empty() {
        let p = crate::fs::expand_tilde(raw);
        if p.is_dir() {
            return std::fs::canonicalize(&p).unwrap_or(p).display().to_string();
        }
        if let Some(par) = p.parent().filter(|d| d.is_dir()) {
            return std::fs::canonicalize(par).unwrap_or_else(|_| par.to_path_buf()).display().to_string();
        }
    }
    let dir: PathBuf = match (mode, preset) {
        (_, "image") => crate::fs::xdg_dir("XDG_PICTURES_DIR", "Pictures"),
        (_, "video") => crate::fs::xdg_dir("XDG_VIDEOS_DIR", "Videos"),
        (_, "audio") => crate::fs::xdg_dir("XDG_MUSIC_DIR", "Music"),
        (_, "archive") => crate::fs::xdg_dir("XDG_DOWNLOAD_DIR", "Downloads"),
        _ => crate::fs::home_dir(),
    };
    std::fs::canonicalize(&dir).unwrap_or(dir).display().to_string()
}

/// Validate paths returned by the host against the request's mode and safety constraints.
pub fn validate_paths(req: &FileRequest, paths: &[String]) -> Option<Vec<String>> {
    if paths.is_empty() {
        return None;
    }
    if (!req.multiple || req.mode == FileMode::Save) && paths.len() > 1 {
        return None;
    }
    let mut clean = Vec::with_capacity(paths.len());
    for raw in paths {
        if raw.is_empty() || raw.len() > PATH_MAX || raw.chars().any(char::is_control) {
            return None;
        }
        let p = Path::new(raw);
        if !p.is_absolute() {
            return None;
        }
        match req.mode {
            FileMode::Folder => {
                if !p.is_dir() {
                    return None;
                }
            }
            FileMode::Open => {
                if !p.exists() || p.is_dir() {
                    return None;
                }
            }
            FileMode::Save => {
                let parent = p.parent()?;
                if !parent.is_dir() || p.is_dir() {
                    return None;
                }
                p.file_name()?;
            }
        }
        clean.push(raw.clone());
    }
    Some(clean)
}

impl Queue {
    pub fn set_host(&mut self, host: Client<FileEvent>) {
        host.send(FileEvent::FileRequest { request: self.active.as_ref().map(|e| e.request.clone()) });
        self.host = Some(host);
    }

    pub fn is_host(&self, client_id: u64) -> bool {
        self.host.as_ref().is_some_and(|h| h.id == client_id)
    }

    pub fn host(&self) -> Option<Client<FileEvent>> {
        self.host.clone()
    }

    pub fn enqueue_socket(&mut self, client: Client<FileEvent>, tag: String, inc: IncomingRequest) {
        self.enqueue(Owner::Socket { client, tag }, inc);
    }

    /// Returns `(request_id, outcome_receiver)` for an in-process caller (e.g., XDG Portal).
    pub fn enqueue_oneshot(&mut self, inc: IncomingRequest) -> (u64, oneshot::Receiver<PickOutcome>) {
        let (tx, rx) = oneshot::channel();
        let id = self.enqueue(Owner::Oneshot { tx }, inc);
        (id, rx)
    }

    fn enqueue(&mut self, owner: Owner, inc: IncomingRequest) -> u64 {
        if self.host.is_none() {
            owner.finish(PickOutcome { state: PickState::Unavailable, paths: vec![], current_filter: String::new(), choices: Default::default() });
            return 0;
        }
        let (mode, preset) = normalize_preset(inc.mode, &inc.preset);
        let multiple = inc.multiple && mode != FileMode::Save;
        let title = if inc.title.trim().is_empty() {
            default_title(mode, &preset)
        } else {
            inc.title.chars().take(TITLE_MAX).collect()
        };
        let accept_label = if inc.accept_label.trim().is_empty() {
            default_accept_label(mode)
        } else {
            inc.accept_label.chars().take(60).collect()
        };
        let start_dir = resolve_start_dir(mode, &preset, &inc.start);
        let filters = if mode == FileMode::Folder {
            vec![]
        } else if inc.filters.is_empty() {
            default_filters(&preset)
        } else {
            inc.filters
        };
        let current_filter = if !inc.current_filter.is_empty() && filters.iter().any(|f| f.id == inc.current_filter) {
            inc.current_filter
        } else {
            filters.first().map(|f| f.id.clone()).unwrap_or_default()
        };

        self.next_id += 1;
        let id = self.next_id;
        let request = FileRequest {
            id,
            mode,
            preset,
            multiple,
            title,
            accept_label,
            start_dir,
            current_name: inc.current_name.chars().take(255).collect(),
            filters,
            current_filter,
            choices: inc.choices,
        };
        self.waiting.push_back(Entry { request, owner });
        self.pump();
        id
    }

    pub fn cancel_socket(&mut self, client_id: u64, tag: &str) {
        if self.active.as_ref().is_some_and(|e| e.owner.is_socket(client_id, Some(tag))) {
            if let Some(e) = self.active.take() {
                e.owner.finish(PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() });
            }
            self.pump();
            return;
        }
        let mut i = 0;
        while i < self.waiting.len() {
            if self.waiting[i].owner.is_socket(client_id, Some(tag)) {
                if let Some(e) = self.waiting.remove(i) {
                    e.owner.finish(PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() });
                }
                continue;
            }
            i += 1;
        }
    }

    /// Cancel a request by its numeric id (used by XDG Portal `Request.Close`).
    pub fn cancel_id(&mut self, id: u64) {
        if id == 0 {
            return;
        }
        if self.active.as_ref().is_some_and(|e| e.request.id == id) {
            if let Some(e) = self.active.take() {
                e.owner.finish(PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() });
            }
            self.pump();
            return;
        }
        if let Some(pos) = self.waiting.iter().position(|e| e.request.id == id)
            && let Some(e) = self.waiting.remove(pos) {
                e.owner.finish(PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() });
            }
    }

    pub fn answer(&mut self, from_id: u64, id: u64, paths: Vec<String>, state: PickState, current_filter: String, choices: HashMap<String, String>) -> bool {
        if !self.is_host(from_id) {
            return false;
        }
        let Some(active) = self.active.as_ref() else { return false };
        if active.request.id != id {
            return false;
        }
        let out = match state {
            PickState::Accept => match validate_paths(&active.request, &paths) {
                Some(valid) => PickOutcome { state: PickState::Accept, paths: valid, current_filter, choices },
                None => return false,
            },
            PickState::Cancel => PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() },
            PickState::Live | PickState::Unavailable => return false,
        };
        if let Some(done) = self.active.take() {
            done.owner.finish(out);
        }
        self.pump();
        true
    }

    pub fn gone(&mut self, client_id: u64) {
        if self.is_host(client_id) {
            self.host = None;
            if let Some(e) = self.active.take() {
                e.owner.finish(PickOutcome { state: PickState::Cancel, paths: vec![], current_filter: String::new(), choices: Default::default() });
            }
            while let Some(e) = self.waiting.pop_front() {
                e.owner.finish(PickOutcome { state: PickState::Unavailable, paths: vec![], current_filter: String::new(), choices: Default::default() });
            }
            return;
        }
        let active_gone = self.active.as_ref().is_some_and(|e| e.owner.is_socket(client_id, None));
        if active_gone {
            self.active = None;
        }
        self.waiting.retain(|e| !e.owner.is_socket(client_id, None));
        if active_gone {
            self.pump();
        }
    }

    pub fn has_active(&self) -> bool {
        self.active.is_some()
    }

    fn pump(&mut self) {
        if self.active.is_none() {
            self.active = self.waiting.pop_front();
        }
        if let Some(h) = &self.host {
            h.send(FileEvent::FileRequest { request: self.active.as_ref().map(|e| e.request.clone()) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::UnboundedReceiver;

    fn empty_req(mode: FileMode, preset: &str) -> IncomingRequest {
        IncomingRequest {
            mode,
            preset: preset.into(),
            multiple: false,
            title: String::new(),
            accept_label: String::new(),
            start: String::new(),
            current_name: String::new(),
            filters: vec![],
            current_filter: String::new(),
            choices: vec![],
        }
    }

    fn drain(rx: &mut UnboundedReceiver<FileEvent>) -> Vec<FileEvent> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    #[test]
    fn host_authorization_blocks_other_slots() {
        assert!(may_host(Some("file-picker")));
        assert!(may_host(Some("aux")));
        assert!(may_manage(Some("file-manager")));
        assert!(may_manage(Some("aux")));
        assert!(may_host(Some("all")));
        assert!(may_host(None));
        assert!(!may_host(Some("panel")));
        assert!(!may_host(Some("wallpaper")));
        assert!(!may_host(Some("launcher")));
    }

    #[test]
    fn without_host_returns_unavailable() {
        let mut q = Queue::default();
        let (c, mut rx) = Client::test(2, Some("wallpaper"));
        q.enqueue_socket(c, "t1".into(), empty_req(FileMode::Open, "image"));
        let evs = drain(&mut rx);
        assert!(matches!(evs.as_slice(), [FileEvent::FilePicked { tag, state: PickState::Unavailable, .. }] if tag == "t1"));
    }

    #[test]
    fn fifo_queue_and_validation() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-q-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("a.png");
        std::fs::write(&f1, b"x").unwrap();

        let mut q = Queue::default();
        let (host, mut hrx) = Client::test(1, Some("file-picker"));
        q.set_host(host);
        drain(&mut hrx);

        let (a, mut arx) = Client::test(2, Some("wallpaper"));
        let (b, mut brx) = Client::test(3, None);
        q.enqueue_socket(a, "t1".into(), empty_req(FileMode::Open, "image"));
        q.enqueue_socket(b, "t2".into(), empty_req(FileMode::Folder, "folder"));

        let Some(FileEvent::FileRequest { request: Some(r1) }) = drain(&mut hrx).pop() else { panic!() };
        assert_eq!(r1.preset, "image");
        // invalid path (directory when expecting file) is rejected
        assert!(!q.answer(1, r1.id, vec![dir.display().to_string()], PickState::Accept, String::new(), Default::default()));
        // non-host cannot answer
        assert!(!q.answer(2, r1.id, vec![f1.display().to_string()], PickState::Accept, String::new(), Default::default()));
        // valid file is accepted and second request is promoted
        assert!(q.answer(1, r1.id, vec![f1.display().to_string()], PickState::Accept, "image".into(), Default::default()));
        let a_evs = drain(&mut arx);
        assert!(matches!(a_evs.as_slice(), [FileEvent::FilePicked { tag, path, state: PickState::Accept, .. }] if tag == "t1" && path == &f1.display().to_string()));

        let Some(FileEvent::FileRequest { request: Some(r2) }) = drain(&mut hrx).pop() else { panic!() };
        assert_eq!(r2.mode, FileMode::Folder);
        assert!(q.answer(1, r2.id, vec![dir.display().to_string()], PickState::Accept, String::new(), Default::default()));
        let b_evs = drain(&mut brx);
        assert!(matches!(b_evs.as_slice(), [FileEvent::FilePicked { tag, state: PickState::Accept, .. }] if tag == "t2"));
        assert!(matches!(drain(&mut hrx).pop(), Some(FileEvent::FileRequest { request: None })));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn oneshot_request_can_be_cancelled_by_id() {
        let mut q = Queue::default();
        let (host, mut hrx) = Client::test(1, Some("file-picker"));
        q.set_host(host);
        drain(&mut hrx);

        let (id, rx) = q.enqueue_oneshot(empty_req(FileMode::Save, "file"));
        assert!(id > 0);
        q.cancel_id(id);
        let out = rx.await.unwrap();
        assert_eq!(out.state, PickState::Cancel);
        assert!(matches!(drain(&mut hrx).pop(), Some(FileEvent::FileRequest { request: None })));
    }
}
