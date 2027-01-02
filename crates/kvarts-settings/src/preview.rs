//! The running shell shows the unsaved edits while they are made: what may be previewed of `pending` goes to
//! kvarts-configd (config.sock). A thread sends it, at most once a frame and only the latest; while there is
//! nothing to preview there is no connection, and the thread sleeps. configd forgets the preview when the
//! connection closes, so also when this program crashes.
use crate::{split_mon_key, split_mouse_key, App};
use kvarts_config::Registry;
use kvarts_proto::{ConfigCommand, ConfigPreview};
use serde_json::Value as Json;
use std::{
    cell::RefCell,
    collections::HashMap,
    io::Write,
    os::unix::net::UnixStream,
    path::Path,
    sync::mpsc,
    time::Duration,
};

const FRAME: Duration = Duration::from_millis(16);

#[derive(Default)]
pub struct Preview {
    last: RefCell<ConfigPreview>,
    sender: RefCell<Option<mpsc::Sender<ConfigPreview>>>,
}

/// what of the unsaved edits may be shown on the shell
fn of(reg: &Registry, pending: &HashMap<String, Json>) -> ConfigPreview {
    let mut out = ConfigPreview::default();
    for (k, v) in pending {
        if split_mouse_key(k).is_some() {
            continue;
        }
        match split_mon_key(k) {
            Some((monitor, key)) if kvarts_config::preview::allowed(reg, key) => {
                out.monitors.entry(monitor.into()).or_default().insert(key.into(), v.clone());
            }
            None if kvarts_config::preview::allowed(reg, k) => {
                out.values.insert(k.clone(), v.clone());
            }
            _ => {}
        }
    }
    out
}

fn connect(path: &Path) -> Option<UnixStream> {
    let sock = UnixStream::connect(path).ok()?;
    // configd sends its snapshots to every client: read them away, or it could not write and would drop us
    let mut incoming = sock.try_clone().ok()?;
    std::thread::spawn(move || std::io::copy(&mut incoming, &mut std::io::sink()));
    Some(sock)
}

fn close(sock: UnixStream) {
    let _ = sock.shutdown(std::net::Shutdown::Both);
}

fn run(path: std::path::PathBuf, rx: mpsc::Receiver<ConfigPreview>) {
    let mut sock: Option<UnixStream> = None;
    while let Ok(mut next) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            next = newer;
        }
        let empty = next.is_empty();
        if sock.is_none() && empty {
            continue;
        }
        let Ok(mut line) = serde_json::to_vec(&ConfigCommand::Preview(next)) else { continue };
        line.push(b'\n');
        // once more on a new connection: configd may have been restarted
        for _ in 0..2 {
            if sock.is_none() {
                sock = connect(&path);
            }
            let Some(s) = sock.as_mut() else { break };
            if s.write_all(&line).is_ok() {
                break;
            }
            sock.take().map(close);
        }
        if empty {
            sock.take().map(close);
        }
        std::thread::sleep(FRAME);
    }
}

impl App {
    /// after every change of `pending`: hand the preview to the sending thread if it differs
    pub(crate) fn sync_preview(&self) {
        let next = of(&self.reg(), &self.pending.borrow());
        if *self.preview.last.borrow() == next {
            return;
        }
        *self.preview.last.borrow_mut() = next.clone();
        let mut sender = self.preview.sender.borrow_mut();
        let tx = sender.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let path = kvarts_ipc::runtime_dir().join("config.sock");
            std::thread::spawn(move || run(path, rx));
            tx
        });
        let _ = tx.send(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mon_key, mouse_key};
    use serde_json::json;
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;

    #[test]
    fn only_previewable_edits_leave_the_window() {
        let reg = Registry::load_from(&[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        let pending = HashMap::from([
            ("theme.colors.accent".to_string(), json!("#fff")),
            ("slot.panel".to_string(), json!("other")),
            (mouse_key("m", "speed"), json!(1)),
            (mon_key("MON", "general.clock24"), Json::Null),
        ]);
        let p = of(&reg, &pending);
        assert_eq!(p.values.keys().collect::<Vec<_>>(), ["theme.colors.accent"]);
        assert_eq!(p.monitors["MON"]["general.clock24"], Json::Null);
    }

    #[test]
    fn the_latest_value_is_sent_and_an_empty_preview_closes_the_connection() {
        let dir = std::env::temp_dir().join(format!("kvarts-settings-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.sock");
        let _ = std::fs::remove_file(&path);
        let server = UnixListener::bind(&path).unwrap();
        let at = |n: u32| ConfigPreview { values: [("k".to_string(), json!(n))].into(), monitors: Default::default() };
        let (tx, rx) = mpsc::channel();
        // queued before the thread runs: one message, the last
        for n in 0..50 {
            tx.send(at(n)).unwrap();
        }
        let sending = std::thread::spawn({
            let path = path.clone();
            move || run(path, rx)
        });
        let (client, _) = server.accept().unwrap();
        let mut lines = BufReader::new(client).lines();
        assert_eq!(lines.next().unwrap().unwrap(), r#"{"cmd":"preview","values":{"k":49}}"#);
        tx.send(ConfigPreview::default()).unwrap();
        assert_eq!(lines.next().unwrap().unwrap(), r#"{"cmd":"preview","values":{}}"#);
        assert!(lines.next().is_none(), "the connection closes");
        drop(tx);
        sending.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
