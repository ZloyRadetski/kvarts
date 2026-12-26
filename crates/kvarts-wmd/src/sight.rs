//! Which windows are seen at this moment and in what order. Only KWin knows the order, so its script is asked; that
//! happens once per screenshot instead of a report on every raised window.

use crate::Shared;
use kvarts_proto::Frame;
use std::{sync::Mutex, time::Duration};
use tokio::sync::oneshot;

static WAITING: Mutex<Option<oneshot::Sender<Vec<Frame>>>> = Mutex::new(None);
/// a screenshot does not wait longer: without the list only picking a window is missing
const PATIENCE: Duration = Duration::from_millis(400);

/// The visible windows, the topmost first; empty if the script does not answer.
pub async fn ask(sh: &Shared) -> Vec<Frame> {
    let (tx, rx) = oneshot::channel();
    *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    if sh.cmd_tx.try_send(r#"{"cmd":"sight"}"#.to_string().into()).is_err() { return Vec::new() }
    tokio::time::timeout(PATIENCE, rx).await.ok().and_then(Result::ok).unwrap_or_default()
}

pub fn answer(json: &str) {
    let list: Vec<Frame> = serde_json::from_str(json).unwrap_or_default();
    if let Some(tx) = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = tx.send(list.into_iter().filter(|f| f.w > 0 && f.h > 0).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_answer_reaches_the_one_who_asked() {
        let (tx, rx) = oneshot::channel();
        *WAITING.lock().unwrap() = Some(tx);
        answer(r#"[{"x":1,"y":-2,"w":30,"h":40},{"x":0,"y":0,"w":0,"h":9}]"#);
        assert_eq!(rx.await.unwrap(), [Frame { x: 1, y: -2, w: 30, h: 40 }]);
        answer("[]"); // nobody waits: nothing happens
    }
}
