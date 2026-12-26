//! kvarts-clipd — the clipboard history. It starts `wl-paste --watch kvarts-clipd push`, which runs once per
//! copy and hands the text to this daemon over `clip.sock`; the shell asks for the list there (permission
//! `clipboard`) and tells it what to put back. Only pinned items are written to disk (0600): the rest is
//! forgotten when the session ends, because a clipboard holds passwords.
use kvarts_ipc::undo::{UNDO_FOR, Undo};
use kvarts_proto::{ClipCommand, ClipEvent, ClipItem, ConfigEvent};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::{broadcast, Notify},
};

/// the list keeps this many items (pinned ones do not count)
const KEEP: usize = 50;
/// a longer text is not history, it is a file someone copied by mistake
const MAX_BYTES: usize = 256 * 1024;
/// the pictures live in tmpfs, that is in RAM: only the newest few are kept, and not more than this much in all
const KEEP_IMAGES: usize = 10;
const MAX_IMAGE_TOTAL: u64 = 64 * 1024 * 1024;
/// a picture bigger than this is not kept
const MAX_IMAGE: usize = 24 * 1024 * 1024;
/// a password manager marks what it copies with this type; such a copy is never kept
const SECRET_TYPE: &str = "x-kde-passwordManagerHint";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn image_dir() -> PathBuf {
    kvarts_ipc::runtime_dir().join("clip")
}

fn mime_of(path: &str) -> String {
    let ext = path.rsplit('.').next().unwrap_or("png");
    format!("image/{}", if ext == "svg" { "svg+xml" } else { ext })
}

fn pinned_file() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state"));
    base.join("kvarts/clipboard-pinned.json")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClipConfig {
    enabled: bool,
    max_items: usize,
    max_images: usize,
}

impl Default for ClipConfig {
    fn default() -> Self {
        Self { enabled: true, max_items: KEEP, max_images: KEEP_IMAGES }
    }
}

impl ClipConfig {
    fn from_snapshot(values: &serde_json::Value) -> Self {
        let c = values.get("clipboard");
        let enabled = c.and_then(|v| v.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(true);
        let max_items = c
            .and_then(|v| v.get("max_items"))
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).clamp(1, 500))
            .unwrap_or(KEEP);
        let max_images = c
            .and_then(|v| v.get("max_images"))
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).min(100))
            .unwrap_or(KEEP_IMAGES);
        Self { enabled, max_items, max_images }
    }
}

struct List {
    /// newest first
    items: Vec<ClipItem>,
    next: u64,
    /// items that left the list; their pictures are deleted by the caller after the lock is released
    gone: Vec<ClipItem>,
    max_items: usize,
    max_images: usize,
}

impl Default for List {
    fn default() -> Self {
        Self { items: Vec::new(), next: 0, gone: Vec::new(), max_items: KEEP, max_images: KEEP_IMAGES }
    }
}

/// a picture path from the socket is trusted only if it sits directly in our own folder and is a plain file
fn valid_image(path: &str) -> bool {
    let p = std::path::Path::new(path);
    p.parent() == Some(image_dir().as_path()) && p.file_name().is_some() && std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

impl List {
    fn push(&mut self, text: String, kind: String, path: String) -> bool {
        if text.trim().is_empty() || text.len() > MAX_BYTES {
            return false;
        }
        let kind = match kind.as_str() {
            "image" | "files" | "text" => kind,
            _ => "text".to_string(),
        };
        if kind == "image" && self.max_images == 0 {
            return false;
        }
        let path = if kind == "image" && valid_image(&path) { path } else { String::new() };
        if kind == "image" && path.is_empty() {
            return false;
        }
        // the same as the newest item: nothing to do
        if self.items.first().is_some_and(|it| it.text == text) {
            return false;
        }
        if let Some(i) = self.items.iter().position(|it| it.text == text) {
            let mut it = self.items.remove(i);
            it.time = now();
            self.items.insert(0, it);
        } else {
            self.next += 1;
            self.items.insert(0, ClipItem { id: self.next, text, time: now(), pinned: false, kind, path });
        }
        self.trim();
        true
    }
    fn set_limits(&mut self, max_items: usize, max_images: usize) -> bool {
        self.max_items = max_items.max(1);
        self.max_images = max_images;
        let before = self.items.len();
        self.trim();
        self.items.len() != before
    }
    fn trim(&mut self) {
        let mut loose = 0;
        let (mut images, mut image_bytes) = (0usize, 0u64);
        let mut dropped = Vec::new();
        let max_items = self.max_items;
        let max_images = self.max_images;
        self.items.retain(|it| {
            let mut keep = it.pinned || { loose += 1; loose <= max_items };
            if keep && !it.pinned && it.kind == "image" {
                let size = std::fs::metadata(&it.path).map_or(0, |m| m.len());
                images += 1;
                image_bytes += size;
                keep = images <= max_images && image_bytes <= MAX_IMAGE_TOTAL;
            }
            if !keep {
                dropped.push(it.clone());
            }
            keep
        });
        self.gone.extend(dropped);
    }
    fn take(&mut self, id: u64) -> Option<ClipItem> {
        let i = self.items.iter().position(|it| it.id == id)?;
        let mut it = self.items.remove(i);
        it.time = now();
        self.items.insert(0, it.clone());
        Some(it)
    }
    /// Takes out what `which` says and hands it over: it is kept for `undo`, its pictures too
    fn remove(&mut self, which: impl Fn(&ClipItem) -> bool) -> Vec<ClipItem> {
        let (gone, rest) = self.items.drain(..).partition(|i| which(i));
        self.items = rest;
        gone
    }
    /// Removed items come back to their place by time; false = none did
    fn restore(&mut self, items: Vec<ClipItem>) -> bool {
        let n = self.items.len();
        for it in items {
            // copied again in the meantime, or a picture that is gone
            if !self.items.iter().any(|i| i.text == it.text) && (it.kind != "image" || valid_image(&it.path)) {
                self.items.push(it);
            }
        }
        let came = self.items.len() != n;
        self.items.sort_by_key(|i| std::cmp::Reverse((i.time, i.id)));
        self.trim();
        came
    }
    /// those of `gone` whose picture no item of the list uses
    fn unused(&self, gone: Vec<ClipItem>) -> Vec<ClipItem> {
        gone.into_iter().filter(|g| g.path.is_empty() || !self.items.iter().any(|i| i.path == g.path)).collect()
    }
    /// what goes to disk: pinned items except pictures (those live in the runtime dir and go with the session)
    fn pinned_json(&self) -> String {
        let pinned: Vec<&ClipItem> = self.items.iter().filter(|i| i.pinned && i.kind != "image").collect();
        serde_json::to_string(&pinned).unwrap_or_default()
    }
}

fn save_pinned(json: &str) {
    let f = pinned_file();
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let tmp = f.with_extension("tmp");
    let ok = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode_0600().open(&tmp).and_then(|mut h| h.write_all(json.as_bytes()));
    if ok.is_ok() {
        let _ = std::fs::rename(&tmp, &f);
    }
}

/// pictures of items that left the list are deleted
fn forget(items: &[ClipItem]) {
    for it in items.iter().filter(|i| i.kind == "image" && valid_image(&i.path)) {
        let _ = std::fs::remove_file(&it.path);
    }
}

trait Mode0600 {
    fn mode_0600(&mut self) -> &mut Self;
}
impl Mode0600 for std::fs::OpenOptions {
    fn mode_0600(&mut self) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        self.mode(0o600)
    }
}

/// `kvarts-clipd push`: run by wl-paste for each new selection; the text is on stdin.
/// IMPORTANT: drain stdin synchronously BEFORE calling `wl-paste --list-types` so we never issue
/// two overlapping Wayland selection transfers against the source app (which breaks Ctrl+V in XWayland/Electron/GTK).
fn push() -> anyhow::Result<()> {
    let mut stdin_buf = Vec::new();
    {
        let mut stdin = std::io::stdin().lock();
        let _ = stdin.by_ref().take((MAX_BYTES + 1) as u64).read_to_end(&mut stdin_buf);
        // Drain any remaining bytes (e.g. large image) before issuing any further wl-paste call
        if stdin_buf.len() > MAX_BYTES {
            let _ = std::io::copy(&mut stdin, &mut std::io::sink());
        }
    }
    let start = std::time::Instant::now();
    let types = Command::new("wl-paste").arg("--list-types").stdin(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    if types.lines().any(|t| t == SECRET_TYPE) {
        return Ok(());
    }
    let kinds: Vec<&str> = types.lines().collect();
    // a slow copy is written to the journal (kvarts-clipd): which type, how big, how long the app took
    let paste = |mime: &str, max: usize| -> Option<Vec<u8>> {
        let t = std::time::Instant::now();
        let out = Command::new("wl-paste").args(["--no-newline", "--type", mime]).stdin(Stdio::null()).output().ok()?;
        if start.elapsed().as_millis() > 300 {
            eprintln!("kvarts-clipd push: {mime}, {} bytes: types {} ms, data {} ms; offered: {}", out.stdout.len(), (t - start).as_millis(), t.elapsed().as_millis(), kinds.join(" "));
        }
        (out.status.success() && out.stdout.len() <= max).then_some(out.stdout)
    };
    // files first (a file manager also offers their names as text), then text (reusing stdin directly!), then a picture
    let (text, kind, path) = if kinds.contains(&"text/uri-list") {
        let Some(b) = paste("text/uri-list", MAX_BYTES) else { return Ok(()) };
        (String::from_utf8_lossy(&b).into_owned(), "files", String::new())
    } else if let Some(mime) = kinds.iter().copied().find(|t| t.starts_with("text/plain")).or_else(|| kinds.iter().copied().find(|t| *t == "TEXT" || *t == "STRING" || *t == "UTF8_STRING")) {
        // Reuse the bytes already piped by `wl-paste --watch` when valid UTF-8 so we don't hit the source app twice
        let text = if !stdin_buf.is_empty() && stdin_buf.len() <= MAX_BYTES {
            match String::from_utf8(stdin_buf) {
                Ok(t) => t,
                Err(_) => {
                    let Some(b) = paste(mime, MAX_BYTES) else { return Ok(()) };
                    let Ok(t) = String::from_utf8(b) else { return Ok(()) };
                    t
                }
            }
        } else if stdin_buf.len() > MAX_BYTES {
            return Ok(());
        } else {
            let Some(b) = paste(mime, MAX_BYTES) else { return Ok(()) };
            let Ok(t) = String::from_utf8(b) else { return Ok(()) };
            t
        };
        (text, "text", String::new())
    } else if let Some(mime) = kinds.iter().copied().find(|t| *t == "image/png").or_else(|| kinds.iter().copied().find(|t| t.starts_with("image/"))) {
        let Some(b) = paste(mime, MAX_IMAGE) else { return Ok(()) };
        // no cryptographic hash crate is in Cargo.lock: two differently seeded SipHash runs (128 bits) name the file;
        // the name is only a dedup key, never a security boundary (the folder is 0700)
        use std::hash::{Hash, Hasher};
        let mut h1 = std::collections::hash_map::DefaultHasher::new();
        b.hash(&mut h1);
        let mut h2 = std::collections::hash_map::DefaultHasher::new();
        (b.len(), 0x9e37_79b9_7f4a_7c15u64).hash(&mut h2);
        b.hash(&mut h2);
        let key = format!("{:016x}{:016x}", h1.finish(), h2.finish());
        let ext: String = mime.trim_start_matches("image/").split('+').next().unwrap_or("png").chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let dir = image_dir();
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        }
        let p = dir.join(format!("{key}.{ext}"));
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode_0600().open(&p)?.write_all(&b)?;
        (format!("image {key}"), "image", p.to_string_lossy().into_owned())
    } else {
        return Ok(());
    };
    let mut s = std::os::unix::net::UnixStream::connect(kvarts_ipc::runtime_dir().join("clip.sock"))?;
    // the daemon writes its snapshot first and only then reads: leaving early would drop the command
    s.set_read_timeout(Some(std::time::Duration::from_secs(1)))?;
    let mut reader = std::io::BufReader::new(s.try_clone()?);
    let mut line = String::new();
    std::io::BufRead::read_line(&mut reader, &mut line)?;
    let cmd = serde_json::to_string(&ClipCommand::Push { text, kind: kind.into(), path })?;
    s.write_all(cmd.as_bytes())?;
    s.write_all(b"\n")?;
    // the answer is the new list; a copy that changes nothing gets none, so the wait ends by the timeout
    line.clear();
    let _ = std::io::BufRead::read_line(&mut reader, &mut line);
    Ok(())
}

fn put_on_clipboard(it: &ClipItem) {
    let (mime, data): (String, Vec<u8>) = match it.kind.as_str() {
        "image" if valid_image(&it.path) => (mime_of(&it.path), std::fs::read(&it.path).unwrap_or_default()),
        "image" => return,
        "files" => ("text/uri-list".into(), it.text.clone().into_bytes()),
        _ => ("text/plain;charset=utf-8".into(), it.text.clone().into_bytes()),
    };
    if data.is_empty() {
        return;
    }
    if let Ok(mut c) = Command::new("wl-copy").arg("--type").arg(mime).stdin(Stdio::piped()).spawn() {
        if let Some(mut i) = c.stdin.take() {
            let _ = i.write_all(&data);
        }
        // wl-copy stays up to serve the selection; it ends when something else is copied
        std::thread::spawn(move || {
            let _ = c.wait();
        });
    }
}

/// `push` runs once per copy (wl-paste --watch): it needs no async runtime, so none is built for it
fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("push") {
        return push();
    }
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(daemon())
}

async fn daemon() -> anyhow::Result<()> {
    let me = std::env::current_exe()?;
    let mut list = List::default();
    let kept: Vec<ClipItem> = std::fs::read_to_string(pinned_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for mut it in kept {
        list.next += 1;
        it.id = list.next;
        it.pinned = true;
        list.items.push(it);
    }
    // pictures of a list that is gone (the daemon was killed): nobody else would delete them
    for e in std::fs::read_dir(image_dir()).into_iter().flatten().flatten() {
        let path = e.path();
        if !list.items.iter().any(|i| std::path::Path::new(&i.path) == path) {
            let _ = std::fs::remove_file(path);
        }
    }
    let list = Arc::new(Mutex::new(list));
    let (events, _) = broadcast::channel(8);
    let tell = {
        let (list, events) = (list.clone(), events.clone());
        move || {
            let _ = events.send(ClipEvent::Items { items: list.lock().unwrap().items.clone() });
        }
    };
    let enabled = Arc::new(AtomicBool::new(true));
    let watcher_child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let watcher_wake = Arc::new(Notify::new());

    // Watch config.sock for clipboard.enabled, clipboard.max_items, clipboard.max_images
    {
        let (list, enabled, watcher_child, watcher_wake, tell) = (
            list.clone(),
            enabled.clone(),
            watcher_child.clone(),
            watcher_wake.clone(),
            tell.clone(),
        );
        tokio::spawn(async move {
            loop {
                if let Ok(s) = tokio::net::UnixStream::connect(kvarts_ipc::runtime_dir().join("config.sock")).await {
                    let mut lines = BufReader::new(s).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str::<ConfigEvent>(&line) else {
                            continue;
                        };
                        let cfg = ClipConfig::from_snapshot(&values);
                        let prev = enabled.swap(cfg.enabled, Ordering::SeqCst);
                        if prev != cfg.enabled {
                            if !cfg.enabled {
                                if let Some(mut ch) = watcher_child.lock().unwrap().take() {
                                    let _ = ch.kill();
                                    let _ = ch.wait();
                                }
                            } else {
                                watcher_wake.notify_one();
                            }
                        }
                        let (trimmed, gone) = {
                            let mut l = list.lock().unwrap();
                            let trimmed = l.set_limits(cfg.max_items, cfg.max_images);
                            (trimmed, std::mem::take(&mut l.gone))
                        };
                        forget(&gone);
                        if trimmed {
                            tell();
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        });
    }

    // the watcher lives only while `clipboard.enabled` is true; if it dies (no Wayland yet) it is started again
    {
        let (enabled, watcher_child, watcher_wake) = (enabled.clone(), watcher_child.clone(), watcher_wake.clone());
        tokio::spawn(async move {
            loop {
                if !enabled.load(Ordering::SeqCst) {
                    watcher_wake.notified().await;
                    continue;
                }
                let me_c = me.clone();
                let child_slot = watcher_child.clone();
                let en = enabled.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    if !en.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(child) = Command::new("wl-paste")
                        .arg("--no-newline")
                        .arg("--watch")
                        .arg(&me_c)
                        .arg("push")
                        .stdout(Stdio::null())
                        .spawn()
                    else {
                        return;
                    };
                    *child_slot.lock().unwrap() = Some(child);
                    loop {
                        let done = {
                            let mut guard = child_slot.lock().unwrap();
                            match guard.as_mut() {
                                Some(ch) => match ch.try_wait() {
                                    Ok(Some(_)) | Err(_) => {
                                        *guard = None;
                                        true
                                    }
                                    Ok(None) => false,
                                },
                                None => true,
                            }
                        };
                        if done {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                })
                .await;
                if enabled.load(Ordering::SeqCst) {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            }
        });
    }
    let snapshot: kvarts_ipc::Snapshot<ClipEvent> = {
        let list = list.clone();
        Arc::new(move || ClipEvent::Items { items: list.lock().unwrap().items.clone() })
    };
    // what was deleted or cleared last
    let removed: Arc<Undo<Vec<ClipItem>>> = Arc::default();
    let runtime = tokio::runtime::Handle::current();
    let on_cmd: kvarts_ipc::OnCommand<ClipCommand> = {
        let (list, enabled, removed) = (list.clone(), enabled.clone(), removed.clone());
        Arc::new(move |c| {
            let mut l = list.lock().unwrap();
            let mut copy = None;
            let mut taken = Vec::new();
            let changed = match c {
                ClipCommand::Push { text, kind, path } => {
                    if enabled.load(Ordering::SeqCst) {
                        l.push(text, kind, path)
                    } else {
                        false
                    }
                }
                ClipCommand::Copy { id } => match l.take(id) {
                    Some(it) => {
                        copy = Some(it);
                        true
                    }
                    None => false,
                },
                ClipCommand::Delete { id } => {
                    taken = l.remove(|i| i.id == id);
                    !taken.is_empty()
                }
                ClipCommand::Pin { id, pinned } => {
                    l.items.iter_mut().filter(|i| i.id == id).for_each(|i| i.pinned = pinned);
                    true
                }
                ClipCommand::Clear => {
                    taken = l.remove(|i| !i.pinned);
                    !taken.is_empty()
                }
                ClipCommand::Undo => match removed.take() {
                    Ok(Some(items)) => l.restore(items),
                    Ok(None) => false,
                    Err(late) => {
                        l.gone.extend(late);
                        false
                    }
                },
            };
            let mut expiring = None;
            if !taken.is_empty() {
                let (n, older) = removed.keep(taken);
                l.gone.extend(older.into_iter().flatten());
                expiring = Some(n);
            }
            let gone = std::mem::take(&mut l.gone);
            let gone = l.unused(gone);
            // file I/O and spawning happen with the list released
            let pinned = changed.then(|| l.pinned_json());
            drop(l);
            forget(&gone);
            if let Some(n) = expiring {
                let (list, removed) = (list.clone(), removed.clone());
                runtime.spawn(async move {
                    tokio::time::sleep(UNDO_FOR).await;
                    if let Some(items) = removed.expire(n) {
                        let gone = list.lock().unwrap().unused(items);
                        forget(&gone);
                    }
                });
            }
            if let Some(it) = copy {
                put_on_clipboard(&it);
            }
            if let Some(json) = pinned {
                save_pinned(&json);
                tell();
            }
        })
    };
    // the list is the user's clipboard: only a package that declared `clipboard` may read it or change it
    let guard = kvarts_ipc::Guard::<ClipEvent, ClipCommand> {
        command: |_| Some("clipboard"),
        event: |e, may| may("clipboard").then_some(e),
    };
    tokio::select! {
        r = kvarts_ipc::serve_guarded("clip", events, snapshot, on_cmd, guard) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_image_paths_are_rejected() {
        assert!(!valid_image("/etc/passwd"));
        assert!(!valid_image("/tmp/x/../../etc/passwd"));
        let mut l = List::default();
        assert!(!l.push("image abc".into(), "image".into(), "/etc/passwd".into()));
        assert!(l.push("hello".into(), "text".into(), "/etc/passwd".into()));
        assert_eq!(l.items[0].path, "");
        // the same text as the newest item changes nothing
        assert!(!l.push("hello".into(), "text".into(), String::new()));
    }

    /// one private folder for the whole test process (the environment is shared between tests)
    fn sandbox() -> &'static std::path::Path {
        static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let d = std::env::temp_dir().join(format!("kvarts-clipd-test-{}", std::process::id()));
            std::fs::create_dir_all(d.join("run/clip")).unwrap();
            std::fs::create_dir_all(d.join("state")).unwrap();
            unsafe {
                std::env::set_var("KVARTS_RUNTIME_DIR", d.join("run"));
                std::env::set_var("XDG_STATE_HOME", d.join("state"));
            }
            d
        })
    }

    fn text(l: &mut List, s: &str) -> bool {
        l.push(s.into(), "text".into(), String::new())
    }

    #[test]
    fn blank_and_oversized_texts_are_not_history() {
        let mut l = List::default();
        assert!(!text(&mut l, ""));
        assert!(!text(&mut l, "  \n\t "));
        assert!(!text(&mut l, &"x".repeat(MAX_BYTES + 1)));
        assert!(text(&mut l, &"x".repeat(MAX_BYTES)));
        assert_eq!(l.items.len(), 1);
    }

    #[test]
    fn newest_first_and_ids_are_never_reused() {
        let mut l = List::default();
        for s in ["a", "b", "c"] {
            text(&mut l, s);
        }
        assert_eq!(l.items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        assert_eq!(l.items.iter().map(|i| i.id).collect::<Vec<_>>(), [3, 2, 1]);
        let id = l.items[0].id;
        l.items.clear();
        text(&mut l, "d");
        assert!(l.items[0].id > id);
    }

    #[test]
    fn copying_an_old_text_again_moves_it_to_the_top_without_a_new_id() {
        let mut l = List::default();
        for s in ["a", "b", "c"] {
            text(&mut l, s);
        }
        assert!(text(&mut l, "a"));
        assert_eq!(l.items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["a", "c", "b"]);
        assert_eq!(l.items[0].id, 1);
        assert_eq!(l.items.len(), 3);
        assert_eq!(l.next, 3);
    }

    #[test]
    fn an_unknown_kind_is_text() {
        let mut l = List::default();
        assert!(l.push("x".into(), "weird".into(), "/etc/passwd".into()));
        assert_eq!(l.items[0].kind, "text");
        assert_eq!(l.items[0].path, "");
        assert!(l.push("a\nb".into(), "files".into(), String::new()));
        assert_eq!(l.items[0].kind, "files");
    }

    #[test]
    fn only_the_newest_fifty_loose_items_are_kept() {
        let mut l = List::default();
        for i in 0..KEEP + 10 {
            text(&mut l, &format!("item {i}"));
        }
        assert_eq!(l.items.len(), KEEP);
        assert_eq!(l.items[0].text, format!("item {}", KEEP + 9));
        assert_eq!(l.items.last().unwrap().text, "item 10");
        assert_eq!(l.gone.len(), 10);
    }

    #[test]
    fn pinned_items_survive_trimming_and_do_not_count() {
        let mut l = List::default();
        text(&mut l, "keep me");
        l.items[0].pinned = true;
        for i in 0..KEEP + 5 {
            text(&mut l, &format!("item {i}"));
        }
        assert_eq!(l.items.len(), KEEP + 1);
        assert!(l.items.iter().any(|i| i.text == "keep me" && i.pinned));
        assert!(l.gone.iter().all(|g| g.text != "keep me"));
    }

    #[test]
    fn taking_an_item_moves_it_to_the_top() {
        let mut l = List::default();
        for s in ["a", "b", "c"] {
            text(&mut l, s);
        }
        let it = l.take(1).unwrap();
        assert_eq!(it.text, "a");
        assert_eq!(l.items[0].id, 1);
        assert_eq!(l.items.len(), 3);
        assert!(l.take(99).is_none());
        assert_eq!(l.items.len(), 3);
    }

    #[test]
    fn pinned_json_lists_pinned_non_image_items_only() {
        let mut l = List::default();
        for s in ["a", "b", "c"] {
            text(&mut l, s);
        }
        l.items[0].pinned = true;
        l.items[2].pinned = true;
        l.items[2].kind = "image".into();
        let v: Vec<ClipItem> = serde_json::from_str(&l.pinned_json()).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].text, "c");
        assert_eq!(List::default().pinned_json(), "[]");
    }

    #[test]
    fn what_was_cleared_comes_back_in_order_and_keeps_its_pictures_until_then() {
        sandbox();
        let mut l = List::default();
        let p = image_dir().join("undo.png");
        std::fs::write(&p, b"png").unwrap();
        text(&mut l, "a");
        l.push("image undo".into(), "image".into(), p.to_string_lossy().into());
        text(&mut l, "c");
        l.items[0].pinned = true;
        let gone = l.remove(|i| !i.pinned);
        assert_eq!((l.items.len(), gone.len()), (1, 2));
        assert!(l.gone.is_empty() && p.exists(), "held, not deleted");
        assert_eq!(l.unused(gone.clone()).len(), 2);
        text(&mut l, "a");
        assert!(l.restore(gone.clone()));
        assert_eq!(l.items.iter().filter(|i| i.text == "a").count(), 1, "copied again: not twice");
        assert!(l.items.iter().any(|i| i.kind == "image"));
        assert!(l.unused(gone).iter().all(|i| i.kind != "image"), "a picture in use is not deleted");
        let one = l.remove(|i| i.kind == "image");
        forget(&one);
        assert!(!p.exists() && !l.restore(one), "without its picture it does not come back");
    }

    #[test]
    fn mime_follows_the_extension() {
        assert_eq!(mime_of("/x/a.png"), "image/png");
        assert_eq!(mime_of("/x/a.jpeg"), "image/jpeg");
        assert_eq!(mime_of("/x/a.svg"), "image/svg+xml");
        assert_eq!(mime_of("noext"), "image/noext");
    }

    #[test]
    fn a_picture_in_our_own_folder_is_accepted_and_symlinks_or_other_folders_are_not() {
        let d = sandbox();
        let dir = image_dir();
        assert_eq!(dir, d.join("run/clip"));
        let good = dir.join("one.png");
        std::fs::write(&good, b"png").unwrap();
        assert!(valid_image(good.to_str().unwrap()));
        let link = dir.join("link.png");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("/etc/passwd", &link).unwrap();
        assert!(!valid_image(link.to_str().unwrap()), "a symlink could point anywhere");
        assert!(!valid_image(dir.to_str().unwrap()), "the folder itself is not a picture");
        assert!(!valid_image(dir.join("missing.png").to_str().unwrap()));
        assert!(!valid_image(dir.join("sub/../one.png").to_str().unwrap()), "no path tricks");
        let elsewhere = d.join("other.png");
        std::fs::write(&elsewhere, b"png").unwrap();
        assert!(!valid_image(elsewhere.to_str().unwrap()));
        assert!(!valid_image(""));
    }

    #[test]
    fn only_the_newest_pictures_stay_in_memory() {
        sandbox();
        let mut l = List::default();
        for i in 0..KEEP_IMAGES + 3 {
            let p = image_dir().join(format!("many{i}.png"));
            std::fs::write(&p, b"png").unwrap();
            assert!(l.push(format!("image {i}x1"), "image".into(), p.to_string_lossy().into()));
        }
        assert_eq!(l.items.iter().filter(|it| it.kind == "image").count(), KEEP_IMAGES);
        assert_eq!(l.gone.len(), 3);
        assert_eq!(l.items[0].text, format!("image {}x1", KEEP_IMAGES + 2));
    }

    #[test]
    fn an_image_item_needs_a_valid_picture() {
        sandbox();
        let mut l = List::default();
        let p = image_dir().join("two.png");
        std::fs::write(&p, b"png").unwrap();
        assert!(l.push("image 1x1".into(), "image".into(), p.to_string_lossy().into()));
        assert_eq!(l.items[0].kind, "image");
        assert_eq!(l.items[0].path, p.to_string_lossy());
        assert!(!l.push("image 2x2".into(), "image".into(), image_dir().join("nope.png").to_string_lossy().into()));
        assert!(!l.push("image 3x3".into(), "image".into(), String::new()));
        assert_eq!(l.items.len(), 1);
    }

    #[test]
    fn forgetting_deletes_only_our_own_pictures() {
        let d = sandbox();
        let ours = image_dir().join("forget-me.png");
        std::fs::write(&ours, b"x").unwrap();
        let foreign = d.join("keep-me.png");
        std::fs::write(&foreign, b"x").unwrap();
        let item = |path: &PathBuf, kind: &str| ClipItem { id: 1, text: "t".into(), time: 0, pinned: false, kind: kind.into(), path: path.to_string_lossy().into() };
        forget(&[item(&ours, "image"), item(&foreign, "image"), item(&foreign, "text")]);
        assert!(!ours.exists());
        assert!(foreign.exists(), "a path outside our folder is never removed, even from a forged item");
    }

    #[test]
    fn pinned_items_are_saved_privately_and_atomically() {
        use std::os::unix::fs::PermissionsExt;
        let d = sandbox();
        assert_eq!(pinned_file(), d.join("state/kvarts/clipboard-pinned.json"));
        save_pinned(r#"[{"id":1}]"#);
        let f = pinned_file();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), r#"[{"id":1}]"#);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        save_pinned("[]");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[]");
        assert!(!f.with_extension("tmp").exists(), "no half-written file is left");
    }

    #[test]
    fn dropped_items_are_collected_for_the_caller_to_clean_up() {
        sandbox();
        let mut l = List::default();
        let p = image_dir().join("old.png");
        std::fs::write(&p, b"x").unwrap();
        assert!(l.push("image old".into(), "image".into(), p.to_string_lossy().into()));
        for i in 0..KEEP {
            text(&mut l, &format!("t{i}"));
        }
        assert_eq!(l.gone.len(), 1);
        assert_eq!(l.gone[0].path, p.to_string_lossy());
        let gone = std::mem::take(&mut l.gone);
        forget(&gone);
        assert!(!p.exists());
    }

    #[test]
    fn the_secret_hint_type_is_the_kde_one() {
        assert_eq!(SECRET_TYPE, "x-kde-passwordManagerHint");
        assert!(KEEP >= 10 && MAX_BYTES >= 64 * 1024 && MAX_IMAGE > MAX_BYTES);
    }

    #[test]
    fn limits_trim_history_and_parse_config_snapshot() {
        let cfg = ClipConfig::from_snapshot(&serde_json::json!({
            "clipboard": { "enabled": false, "max_items": 15, "max_images": 0 }
        }));
        assert!(!cfg.enabled);
        assert_eq!(cfg.max_items, 15);
        assert_eq!(cfg.max_images, 0);

        let mut l = List::default();
        for i in 0..10 {
            text(&mut l, &format!("item-{i}"));
        }
        l.items[9].pinned = true;
        assert!(l.set_limits(3, 0));
        // 3 newest unpinned + 1 pinned = 4 kept
        assert_eq!(l.items.len(), 4);
        assert!(l.items.iter().any(|it| it.pinned));
    }
}
