//! The Kvarts file chooser client (`files.sock`, served by `kvarts-filed` and `kvarts-slot@file-picker`).
//! Used by Settings, CLI helpers, and future tools (screenshots, profile export). Blocking calls: run on a worker thread.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use kvarts_config::i18n::tr;
use kvarts_proto::{FileCommand, FileEvent, FileFilter, FileMode, PickState};

/// Outcome of a file dialog call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogOutcome {
    Accepted(Vec<PathBuf>),
    Canceled,
    Unavailable,
}

/// Rich file chooser request for Rust callers (`open`, `save`, `folder`, `multiple`, `filters`).
#[derive(Debug, Clone, Default)]
pub struct DialogRequest {
    pub mode: FileMode,
    pub preset: String,
    pub multiple: bool,
    pub title: String,
    pub accept_label: String,
    pub start: PathBuf,
    pub current_name: String,
    pub filters: Vec<FileFilter>,
}

/// The header of the dialog when the asker gives none. `what`: file | image | video | audio | media | archive | folder
pub fn title(what: &str) -> String {
    match what {
        "folder" => tr("Choose a folder"),
        "image" => tr("Choose a picture"),
        "video" => tr("Choose a video"),
        "audio" => tr("Choose audio"),
        "media" => tr("Choose media"),
        "archive" => tr("Choose a package (archive or file)"),
        _ => tr("Choose a file"),
    }
}

/// Ask `kvarts-filed` for one or more paths using a full [`DialogRequest`].
pub fn pick(req: DialogRequest) -> DialogOutcome {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let tag = format!("dialog:{}:{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));

    let sock_path = kvarts_ipc::runtime_dir().join("files.sock");
    let Ok(mut sock) = UnixStream::connect(&sock_path) else {
        return DialogOutcome::Unavailable;
    };
    let cmd = FileCommand::PickFile {
        tag: tag.clone(),
        mode: req.mode,
        preset: req.preset,
        multiple: req.multiple,
        title: req.title,
        accept_label: req.accept_label,
        start: req.start.display().to_string(),
        current_name: req.current_name,
        filters: req.filters,
        current_filter: String::new(),
        choices: vec![],
    };
    let Ok(mut line) = serde_json::to_vec(&cmd) else {
        return DialogOutcome::Unavailable;
    };
    line.push(b'\n');
    if sock.write_all(&line).is_err() {
        return DialogOutcome::Unavailable;
    }

    let mut rd = BufReader::new(sock);
    let mut buf = String::new();
    loop {
        buf.clear();
        match rd.read_line(&mut buf) {
            Ok(0) | Err(_) => return DialogOutcome::Canceled,
            Ok(_) => {
                if let Ok(FileEvent::FilePicked { tag: t, path, paths, state, .. }) = serde_json::from_str(&buf) {
                    if t != tag {
                        continue;
                    }
                    return match state {
                        PickState::Accept => {
                            let mut out: Vec<PathBuf> = paths.into_iter().filter(|p| !p.is_empty()).map(PathBuf::from).collect();
                            if out.is_empty() && !path.is_empty() {
                                out.push(PathBuf::from(path));
                            }
                            if out.is_empty() { DialogOutcome::Canceled } else { DialogOutcome::Accepted(out) }
                        }
                        PickState::Unavailable => DialogOutcome::Unavailable,
                        PickState::Cancel | PickState::Live => DialogOutcome::Canceled,
                    };
                }
            }
        }
    }
}

/// Ask the user for a single path, starting in `start`.
pub fn choose_outcome(what: &str, title: &str, start: &Path) -> DialogOutcome {
    let mode = if what == "folder" { FileMode::Folder } else { FileMode::Open };
    pick(DialogRequest {
        mode,
        preset: what.to_string(),
        multiple: false,
        title: title.to_string(),
        accept_label: String::new(),
        start: start.to_path_buf(),
        current_name: String::new(),
        filters: vec![],
    })
}

/// Convenience wrapper returning `Option<PathBuf>`.
pub fn choose(what: &str, title: &str, start: &Path) -> Option<PathBuf> {
    match choose_outcome(what, title, start) {
        DialogOutcome::Accepted(mut paths) => paths.pop(),
        DialogOutcome::Canceled | DialogOutcome::Unavailable => None,
    }
}

/// KWin keeps a window that another process opens for us (e.g. Dolphin) behind ours: watch the window
/// list (`kvarts-wmd`) for a few seconds and bring the first new window — or one whose title mentions
/// `hint` (Dolphin may open a tab in a window it already has) — to the front.
pub fn raise_next(hint: String) {
    std::thread::spawn(move || {
        let dir = kvarts_ipc::runtime_dir();
        let Ok(mut sock) = UnixStream::connect(dir.join("wm.sock")) else { return };
        let _ = sock.set_read_timeout(Some(std::time::Duration::from_millis(400)));
        let Ok(rd) = sock.try_clone() else { return };
        let mut r = BufReader::new(rd);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        let mut known: std::collections::HashSet<String> = Default::default();
        let mut line = String::new();
        while std::time::Instant::now() < deadline {
            line.clear();
            match r.read_line(&mut line) {
                Ok(0) => return,
                Ok(_) => {}
                Err(_) => continue,
            }
            match serde_json::from_str::<kvarts_proto::Event>(&line) {
                Ok(kvarts_proto::Event::Snapshot { windows, .. }) => known.extend(windows.into_iter().map(|w| w.id)),
                Ok(kvarts_proto::Event::Upsert { window: w }) => {
                    let fresh = known.insert(w.id.clone()) && w.app != "kvarts-settings" && w.app != "quickshell";
                    let named = !hint.is_empty() && w.title.contains(&hint);
                    if fresh || named {
                        let cmd = serde_json::to_string(&kvarts_proto::Command::Activate { id: w.id }).unwrap_or_default();
                        let _ = sock.write_all(format!("{cmd}\n").as_bytes());
                        return;
                    }
                }
                _ => {}
            }
        }
    });
}
