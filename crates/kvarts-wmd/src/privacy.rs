//! Who is watching the screen and using the camera right now: one list for the privacy dot, the panel and whatever comes next.
//!
//! Every stream that leaves `kvarts-wmd` is announced here: the portal's (Discord, OBS, a browser) and the recorder's.
//! The list is served on `privacy.sock`. It names windows by id only: titles stay with `windows.read`.
//! Not seen: an X11 program reading other X11 windows, it asks nobody.

use crate::cameras;
use kvarts_proto::{CameraUse, Screencast, PrivacyCommand, PrivacyEvent, ScreencastKind, ScreencastTarget, ScreenPickResult};
use std::{
    sync::{Arc, LazyLock, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

const PERMISSION: &str = "privacy";

/// ends a stream on the user's word; `None` = it is ours, its own program stops it
type Stop = Option<Arc<dyn Fn() + Send + Sync>>;

struct Registry {
    next: u64,
    list: Vec<(Screencast, Stop)>,
    cameras: Vec<CameraUse>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry { next: 0, list: Vec::new(), cameras: Vec::new() });
static EVENTS: LazyLock<broadcast::Sender<PrivacyEvent>> = LazyLock::new(|| broadcast::channel(16).0);

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

fn state(r: &Registry) -> PrivacyEvent {
    let casts: Vec<Screencast> = r.list.iter().map(|(c, _)| c.clone()).collect();
    // the replay runs all day long: a dot that is always on says nothing
    PrivacyEvent::State { screen: casts.iter().any(|c| c.kind != ScreencastKind::Replay), casts, camera: !r.cameras.is_empty(), cameras: r.cameras.clone() }
}

pub fn subscribe() -> broadcast::Receiver<PrivacyEvent> {
    EVENTS.subscribe()
}

pub fn current() -> PrivacyEvent {
    state(&registry())
}

/// a stream on the list; dropping it takes it off
pub struct Listed(u64);

impl Drop for Listed {
    fn drop(&mut self) {
        let mut r = registry();
        r.list.retain(|(c, _)| c.id != self.0);
        let _ = EVENTS.send(state(&r));
    }
}

pub fn target(picked: &ScreenPickResult) -> ScreencastTarget {
    match picked {
        ScreenPickResult::Output { name } => ScreencastTarget::Output { name: name.clone() },
        ScreenPickResult::Window { id, .. } => ScreencastTarget::Window { id: id.clone() },
        ScreenPickResult::Region { output, .. } => ScreencastTarget::Region { output: output.clone() },
    }
}

/// `app`: who watches, as the portal names it; "" = unknown
pub fn add(kind: ScreencastKind, app: &str, target: ScreencastTarget, stop: Stop) -> Listed {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let mut r = registry();
    r.next += 1;
    let id = r.next;
    r.list.push((Screencast { id, kind, app: app.to_string(), target, since }, stop));
    let _ = EVENTS.send(state(&r));
    Listed(id)
}

fn set_cameras(list: Vec<CameraUse>) {
    let mut r = registry();
    if r.cameras != list {
        r.cameras = list;
        let _ = EVENTS.send(state(&r));
    }
}

fn stop(id: u64) {
    // called without the lock: stopping drops the `Listed`
    let stop = registry().list.iter().find(|(c, _)| c.id == id).and_then(|(_, s)| s.clone());
    if let Some(stop) = stop {
        stop();
    }
}

/// without the permission only the fact is told, not who and what
fn seen(e: PrivacyEvent, may: &dyn Fn(&str) -> bool) -> Option<PrivacyEvent> {
    if may(PERMISSION) {
        return Some(e);
    }
    let PrivacyEvent::State { screen, camera, .. } = e;
    Some(PrivacyEvent::State { screen, casts: vec![], camera, cameras: vec![] })
}

pub fn spawn() {
    cameras::watch("/dev".into(), set_cameras);
    tokio::spawn(async {
        let guard = kvarts_ipc::Guard { command: |_| Some(PERMISSION), event: seen };
        let on_cmd = Arc::new(|PrivacyCommand::Stop { id }| stop(id));
        if let Err(e) = kvarts_ipc::serve_guarded("privacy", EVENTS.clone(), Arc::new(|| state(&registry())), on_cmd, guard).await {
            eprintln!("kvarts-wmd: privacy.sock: {e:#}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> (bool, Vec<Screencast>) {
        let PrivacyEvent::State { screen, casts, .. } = state(&registry());
        (screen, casts)
    }

    // one test: the list is one for the whole process
    #[test]
    fn a_stream_is_listed_while_it_lives_and_can_be_stopped() {
        let replay = add(ScreencastKind::Replay, "", ScreencastTarget::Output { name: "DP-1".into() }, None);
        assert!(!now().0, "the replay alone does not light the dot");

        let held: Arc<Mutex<Option<Listed>>> = Default::default();
        let on_stop = held.clone();
        let picked = ScreenPickResult::Window { id: "{w1}".into(), title: "my bank".into(), output: "DP-1".into() };
        let share = add(ScreencastKind::Share, "discord", target(&picked), Some(Arc::new(move || drop(on_stop.lock().unwrap().take()))));
        let id = share.0;
        *held.lock().unwrap() = Some(share);
        let (active, casts) = now();
        assert!(active && casts.len() == 2);
        assert!(!serde_json::to_string(&casts).unwrap().contains("my bank"), "no titles");

        // without the permission: the fact only
        set_cameras(vec![CameraUse { app: "obs".into(), device: "C920".into() }]);
        let e = state(&registry());
        assert_eq!(seen(e.clone(), &|_| false), Some(PrivacyEvent::State { screen: true, casts: vec![], camera: true, cameras: vec![] }));
        assert_eq!(seen(e.clone(), &|p| p == PERMISSION), Some(e));

        stop(replay.0);
        assert_eq!(now().1.len(), 2, "ours is not stopped from here");
        stop(id);
        assert!(!now().0 && now().1.len() == 1);
        stop(id);
        drop(replay);
        assert!(now().1.is_empty());
    }
}
