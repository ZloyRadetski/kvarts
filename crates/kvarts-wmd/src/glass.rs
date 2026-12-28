//! Glass: keeps the KWin effect `kwin/glass` loaded only while `glass.json` asks for glass, in the manner of `snow`.
//! The file is written by the settings daemon and the shell; the effect reads it by itself.

use crate::effect::{Bus, Kwin, TRIES};
use kvarts_config::fswatch;
use serde_json::Value;
use std::{path::{Path, PathBuf}, sync::OnceLock, time::Duration};
use tokio::sync::watch;

const EFFECT: &str = "kvartsglass";

static WISH: OnceLock<watch::Sender<bool>> = OnceLock::new();

pub fn start(conn: zbus::Connection) {
    if kvarts_config::apply::disabled() {
        eprintln!("kvarts-wmd: KVARTS_NO_APPLY: the glass effect is left alone");
        return;
    }
    let dir = kvarts_ipc::runtime_dir();
    let file = dir.join("glass.json");
    let (tx, rx) = watch::channel(false);
    if WISH.set(tx.clone()).is_err() { return }
    let _ = std::fs::create_dir_all(&dir);
    let (seen, first, told) = (file.clone(), file.clone(), tx.clone());
    fswatch::watch("kvarts-wmd: glass", move || fswatch::Paths { dirs: Vec::new(), files: vec![seen.clone()] }, move || {
        if let Some(new) = wanted(&file) { told.send_if_modified(|now| std::mem::replace(now, new) != new); }
    });
    // after the watch: at login configd writes the file at the same moment
    if wanted(&first) == Some(true) { tx.send_replace(true); }
    tokio::spawn(work(Bus(conn, EFFECT), rx, dir.join("glass-active")));
}

/// KWin's script has (re)started: a new KWin knows nothing of the effect
pub fn kwin_is_back() {
    if let Some(tx) = WISH.get() { tx.send_modify(|_| {}); }
}

/// does the file ask for glass? `None`: it cannot be read, so the last good one holds
fn wanted(file: &Path) -> Option<bool> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return (e.kind() == std::io::ErrorKind::NotFound).then_some(false),
    };
    let v: Value = serde_json::from_str(&text).ok()?;
    let materials = v.as_object()?.get("materials").and_then(Value::as_object);
    let glass = materials.is_some_and(|m| m.values().any(|m| matches!(m["kind"].as_str(), Some("glass" | "frosted"))));
    Some(glass && v["off"] != true)
}

async fn work(kwin: impl Kwin, mut wish: watch::Receiver<bool>, active: PathBuf) {
    let (mut tries, mut told) = (0, false);
    loop {
        let (fresh, want) = { let w = wish.borrow_and_update(); (w.has_changed(), *w) };
        if fresh { tries = 0; }
        let mut again = None;
        match kwin.loaded().await {
            None if tries < TRIES => {
                tries += 1;
                again = Some(Duration::from_secs(1));
            }
            None => {}
            Some(false) => {
                // left behind by a KWin that crashed: without the effect the shell has to draw densely
                let _ = std::fs::remove_file(&active);
                if want {
                    let ok = kwin.load().await;
                    if !ok && !told { eprintln!("kvarts-wmd: glass is asked for, but KWin has no effect {EFFECT}: it is not built (kwin/glass/build.sh) or KWin cannot run it"); }
                    told = !ok;
                }
            }
            Some(true) if !want => kwin.unload().await,
            Some(true) => {}
        }
        let wait = async { match again { Some(t) => tokio::time::sleep(t).await, None => std::future::pending().await } };
        tokio::select! {
            r = wish.changed() => if r.is_err() { return },
            _ = wait => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::mock::Mock;

    fn temp(name: &str) -> PathBuf { std::env::temp_dir().join(format!("kvarts-glass-{name}-{}", std::process::id())) }

    async fn ms(n: u64) {
        tokio::time::sleep(Duration::from_millis(n)).await;
        for _ in 0..20 { tokio::task::yield_now().await; }
    }

    #[test]
    fn loads_only_while_glass_is_asked_for() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        tokio::task::LocalSet::new().block_on(&rt, async {
            let active = temp("active");
            std::fs::write(&active, "").unwrap();
            let kwin = Mock::default();
            kwin.0.borrow_mut().silent = 3;
            let (tx, rx) = watch::channel(false);
            tokio::task::spawn_local(work(kwin.clone(), rx, active.clone()));
            ms(10_000).await;
            assert!(kwin.log().is_empty() && !active.exists(), "a stale mark goes");
            tx.send_replace(true);
            ms(100).await;
            assert_eq!(kwin.log(), ["load"]);
            tx.send_modify(|_| {});
            ms(100).await;
            assert!(kwin.log().is_empty());
            // a new KWin
            kwin.0.borrow_mut().loaded = false;
            tx.send_modify(|_| {});
            ms(100).await;
            assert_eq!(kwin.log(), ["load"]);
            tx.send_replace(false);
            ms(100).await;
            assert_eq!(kwin.log(), ["unload"]);
        });
    }

    #[test]
    fn what_the_file_asks_for() {
        let file = temp("json");
        let ask = |text: &str| { std::fs::write(&file, text).unwrap(); wanted(&file) };
        assert_eq!(ask(r#"{"materials":{"panel":{"kind":"glass"}}}"#), Some(true));
        assert_eq!(ask(r#"{"off":false,"materials":{"a":{"kind":"solid"},"b":{"kind":"frosted"}}}"#), Some(true));
        assert_eq!(ask(r#"{"off":true,"materials":{"panel":{"kind":"glass"}}}"#), Some(false));
        assert_eq!(ask(r#"{"materials":{"panel":{"kind":"solid"}}}"#), Some(false));
        assert_eq!(ask("{}"), Some(false));
        assert_eq!(ask("{\"mat"), None);
        assert_eq!(ask("[]"), None);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(wanted(&file), Some(false));
    }
}
