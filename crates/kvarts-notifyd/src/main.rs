//! kvarts-notifyd — freedesktop notification server.
//! Apps -> D-Bus -> here -> unix socket `notify.sock` (JSON lines) -> shell renders popups.
mod history;
mod picture;

use anyhow::{Context, Result};
use futures_util::StreamExt;
use history::History;
use kvarts_config::notify_apps;
use kvarts_ipc::undo::{UNDO_FOR, Undo};
use kvarts_proto::{Action, FileAct, FileCommand, FileEvent, HistoryItem, NotifCommand, NotifEvent, Notification};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{broadcast, mpsc};
use zbus::{interface, message::Header, object_server::SignalEmitter, zvariant::OwnedValue, Connection};

const PATH: &str = "/org/freedesktop/Notifications";

const MAX_SUMMARY: usize = 200;
const MAX_BODY: usize = 4 * 1024;
const MAX_ACTIONS: usize = 10;
const MAX_LIVE: usize = 50;
const MAX_TIMEOUT_MS: u32 = 10 * 60 * 1000;
/// how long a popup waits for the thumbnail of its file; a later one is put in when it comes
const THUMB_WAIT: Duration = Duration::from_millis(700);
/// a popup the pointer has left stays at least this long, unless its whole time is shorter
const AFTER_HOLD_MS: u32 = 1500;

/// cut at `max` bytes on a character boundary
fn clip(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut n = max;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s.truncate(n);
    }
    s
}

/// Body markup: only `<b> <i> <u> <br>` survive, without attributes; every other tag (`<img>`, `<a>`, ...) is removed.
/// A lone `<` is escaped. The result is safe for Qt's StyledText.
fn sanitize_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('>') {
            Some(j) => {
                let tag = after[..j].trim().trim_end_matches('/').trim().to_ascii_lowercase();
                let (closing, name) = match tag.strip_prefix('/') {
                    Some(n) => (true, n.trim()),
                    None => (false, tag.as_str()),
                };
                let name = name.split_whitespace().next().unwrap_or("");
                match name {
                    "b" | "i" | "u" => out.push_str(&format!("<{}{name}>", if closing { "/" } else { "" })),
                    "br" if !closing => out.push_str("<br>"),
                    _ => {}
                }
                rest = &after[j + 1..];
            }
            None => {
                out.push_str("&lt;");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// settings read at most every few seconds, not once per notification
#[derive(Clone)]
struct Cfg {
    timeout: f64,
    history: usize,
    sound: bool,
    /// apps that get no system sound
    muted: Vec<String>,
    /// screenshots and recordings pop up under "do not disturb" too
    shots_dnd: bool,
}
fn cfg() -> Cfg {
    static CACHE: Mutex<Option<(std::time::Instant, Cfg)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((at, v)) = c.as_ref() {
        if at.elapsed() < Duration::from_secs(5) {
            return v.clone();
        }
    }
    let st = kvarts_config::Store::load();
    let v = Cfg {
        timeout: st.get_f64("notifications.timeout", 6.0),
        history: st.get_f64("notifications.history", 50.0).clamp(0.0, 1000.0) as usize,
        sound: st.get_bool("look.sounds", true) && st.get_bool("look.sound_notify", true),
        muted: st.get("look.sound_muted_apps").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default(),
        shots_dnd: st.get_bool("notifications.shots_dnd", true),
    };
    *c = Some((std::time::Instant::now(), v.clone()));
    v
}

/// What to hand to `kvarts-look play`, if anything. A file the app sends is its own sound: it plays
/// whatever the system sounds are set to. The system sound is for apps that leave the sound to us.
fn sound_of(suppress: bool, file: Option<String>, name: Option<String>, urgency: u8, system: bool) -> Option<String> {
    if suppress {
        return None;
    }
    // a relative path would be taken for an event name
    if let Some(f) = file.map(|f| f.strip_prefix("file://").map(str::to_owned).unwrap_or(f)).filter(|f| f.starts_with('/')) {
        return Some(f);
    }
    system.then(|| name.unwrap_or_else(|| if urgency == 2 { "dialog-warning".into() } else { "message-new-instant".into() }))
}

/// at most one sound process per this interval
fn sound_allowed() -> bool {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut l = LAST.lock().unwrap();
    if l.is_some_and(|t| t.elapsed() < Duration::from_millis(300)) {
        return false;
    }
    *l = Some(std::time::Instant::now());
    true
}

#[derive(Default)]
struct Inner {
    next_id: u32,
    list: Vec<(Notification, Clock)>,
    gen_: u64,
    /// under the pointer now: their time does not run
    held: HashSet<u32>,
    /// where they are kept; empty = nothing is kept (tests)
    pictures: std::path::PathBuf,
    /// pictures already kept, whose notification is not in a list yet
    coming: Vec<String>,
    history: History,
    /// ids whose program has not been told that they are closed: only these have buttons that answer
    open: HashMap<u32, Open>,
    /// what was taken out of the history last; its pictures stay on disk as long
    removed: Undo<Vec<HistoryItem>>,
}
struct Open {
    /// the unique bus name of the sender
    owner: String,
    /// stays open in the history when its popup is gone
    keep: bool,
    /// an action does not close it
    resident: bool,
}
/// What goes out on the bus, in order
#[derive(Debug, PartialEq)]
enum Out {
    /// only to the sender
    Action { to: String, id: u32, key: String },
    Closed { id: u32, reason: u32 },
}
/// The time of a popup
#[derive(Default)]
struct Clock {
    /// generation: a timer started for an older one does nothing
    gen_: u64,
    /// when it closes; None = it does not run
    until: Option<std::time::Instant>,
    /// what is left while it does not run
    left_ms: u32,
}
impl Clock {
    fn left(&self) -> u32 {
        self.until.map_or(self.left_ms, |t| t.saturating_duration_since(std::time::Instant::now()).as_millis() as u32)
    }
}
impl Inner {
    /// as it is sent now, with the time it has left
    fn sent(&self, (n, clock): &(Notification, Clock)) -> Notification {
        Notification { left_ms: clock.left(), held: self.held.contains(&n.id), ..n.clone() }
    }
    fn any(&self) -> impl Iterator<Item = &Notification> {
        self.list.iter().map(|(n, _)| n).chain(self.history.items.iter().map(|x| &x.notification))
    }
    fn listed(&self, id: u32) -> bool {
        self.list.iter().any(|(n, _)| n.id == id)
    }
    /// still somewhere an action can be pressed, or can come back to with `undo`
    fn kept(&self, id: u32) -> bool {
        self.history.has(id) || self.removed.peek(|r| r.is_some_and(|r| r.iter().any(|x| x.notification.id == id)))
    }
    /// May this sender take over the id of an older notification: not one of another program
    fn may_replace(&self, id: u32, sender: &str) -> bool {
        match self.open.get(&id) {
            Some(o) => o.owner == sender,
            None => !self.removed.peek(|r| r.is_some_and(|r| r.iter().any(|x| x.notification.id == id))),
        }
    }
    fn prune(&self) {
        let held = |p: &str| self.removed.peek(|r| r.is_some_and(|r| r.iter().any(|x| x.notification.image == p)));
        picture::prune(&self.pictures, &|p| self.coming.iter().any(|x| x == p) || self.any().any(|n| n.image == p) || held(p));
    }
}
struct Core {
    inner: Mutex<Inner>,
    events: broadcast::Sender<NotifEvent>,
    out: mpsc::UnboundedSender<Out>,
}
impl Core {
    /// returns true if it existed
    fn remove(&self, id: u32) -> bool {
        let mut i = self.inner.lock().unwrap();
        let n = i.list.len();
        i.list.retain(|(x, _)| x.id != id);
        let removed = i.list.len() != n;
        i.held.remove(&id);
        if removed {
            i.prune();
            let _ = self.events.send(NotifEvent::Close { id });
        }
        removed
    }

    fn closed(&self, id: u32, reason: u32) {
        let _ = self.out.send(Out::Closed { id, reason });
    }

    fn saved(&self, i: &mut Inner) {
        i.history.save();
        i.prune();
        let _ = self.events.send(NotifEvent::History { history: i.history.items.clone(), dnd: i.history.dnd });
    }

    /// Tell the programs about what is nowhere any more: no popup, and not kept in the history
    fn settle(&self, i: &mut Inner, reason: u32) {
        let gone: Vec<u32> = i.open.iter().filter(|(id, o)| !i.listed(**id) && !(o.keep && i.kept(**id))).map(|x| *x.0).collect();
        let mut changed = false;
        for id in gone {
            i.open.remove(&id);
            changed |= i.history.strip(id);
            self.closed(id, reason);
        }
        if changed {
            self.saved(i);
        }
    }

    /// Closed for good (the user, the program itself, an action): the popup goes, and so do the buttons
    fn dismiss(&self, id: u32, reason: u32) {
        let popup = self.remove(id);
        let mut i = self.inner.lock().unwrap();
        let open = i.open.remove(&id).is_some();
        if open && i.history.strip(id) {
            self.saved(&mut i);
        }
        if popup || open {
            self.closed(id, reason);
        }
    }

    /// An action was pressed, on a popup or in the history
    fn invoke(&self, id: u32, key: String) {
        let answer = {
            let i = self.inner.lock().unwrap();
            let has = |n: &Notification| n.id == id && (n.actions.iter().any(|a| a.key == key) || n.has_default && key == "default");
            match i.open.get(&id) {
                Some(o) if i.any().any(has) => Some((o.owner.clone(), o.resident)),
                Some(_) => return,
                None => None,
            }
        };
        // nobody waits for it: the popup only closes
        let Some((to, resident)) = answer else { return self.dismiss(id, 2) };
        let _ = self.out.send(Out::Action { to, id, key });
        if !resident {
            self.dismiss(id, 2);
        }
    }

    /// `CloseNotification`: only for one's own
    fn close_by(&self, id: u32, sender: &str) {
        if self.inner.lock().unwrap().open.get(&id).is_none_or(|o| o.owner == sender) {
            self.dismiss(id, 3);
        }
    }

    /// The program left the bus: its buttons answer nobody
    fn name_gone(&self, name: &str) {
        let mut i = self.inner.lock().unwrap();
        let ids: Vec<u32> = i.open.iter().filter(|(_, o)| o.owner == name).map(|x| *x.0).collect();
        let mut changed = false;
        for id in ids {
            i.open.remove(&id);
            changed |= i.history.strip(id);
        }
        if changed {
            self.saved(&mut i);
        }
    }

    /// The pointer came over a popup or left it: its time stops, or goes on from where it stopped.
    /// Returns the time to run now.
    fn hold(&self, id: u32, on: bool) -> Option<u32> {
        let mut i = self.inner.lock().unwrap();
        let k = i.list.iter().position(|(n, _)| n.id == id)?;
        let changed = if on { i.held.insert(id) } else { i.held.remove(&id) };
        if !changed {
            return None;
        }
        let (n, clock) = &mut i.list[k];
        if n.timeout_ms == 0 {
            return None;
        }
        if on {
            clock.left_ms = clock.left().max(AFTER_HOLD_MS.min(n.timeout_ms));
            clock.until = None;
        }
        let left_ms = clock.left_ms;
        let _ = self.events.send(NotifEvent::Time { id, left_ms, held: on });
        (!on).then_some(left_ms)
    }

    /// Close a popup when its time is over, unless it is replaced or held before that
    fn close_later(self: &Arc<Self>, id: u32, ms: u32) {
        let gen_ = {
            let mut i = self.inner.lock().unwrap();
            i.gen_ += 1;
            let gen_ = i.gen_;
            let held = i.held.contains(&id);
            let Some((_, clock)) = i.list.iter_mut().find(|(n, _)| n.id == id) else { return };
            let until = (ms > 0 && !held).then(|| std::time::Instant::now() + Duration::from_millis(ms as u64));
            *clock = Clock { gen_, until, left_ms: ms };
            if until.is_none() {
                return;
            }
            gen_
        };
        let core = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(ms as u64)).await;
            let over = {
                let i = core.inner.lock().unwrap();
                !i.held.contains(&id) && i.list.iter().any(|(x, clock)| x.id == id && clock.gen_ == gen_)
            };
            if over && core.remove(id) {
                core.settle(&mut core.inner.lock().unwrap(), 1);
            }
        });
    }

    /// Give a notification its picture after it was shown
    fn set_image(&self, id: u32, file: &str, image: String, (w, h): (u32, u32)) {
        let set = |n: &mut Notification| {
            let same = n.id == id && n.image.is_empty() && n.files.first().is_some_and(|f| f == file);
            if same {
                (n.image, n.image_w, n.image_h) = (image.clone(), w, h);
            }
            same
        };
        {
            let mut i = self.inner.lock().unwrap();
            if let Some(k) = i.list.iter_mut().position(|x| set(&mut x.0)) {
                let _ = self.events.send(NotifEvent::Notify { notification: i.sent(&i.list[k]) });
            }
        }
        self.history(|h| h.items.iter_mut().any(|x| set(&mut x.notification)));
    }

    /// Take entries out of the history; `undo` brings them back until the next removal or `UNDO_FOR`
    fn take_out(self: &Arc<Self>, which: impl Fn(&HistoryItem) -> bool) {
        let n = {
            let mut i = self.inner.lock().unwrap();
            let gone = i.history.take(which);
            if gone.is_empty() {
                return;
            }
            let (n, _older) = i.removed.keep(gone);
            self.saved(&mut i);
            // what was removed before this is now gone for good
            self.settle(&mut i, 2);
            n
        };
        let core = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(UNDO_FOR).await;
            let mut i = core.inner.lock().unwrap();
            if i.removed.expire(n).is_some() {
                i.prune();
                core.settle(&mut i, 2);
            }
        });
    }

    fn undo(&self) {
        let keep = cfg().history;
        let taken = self.inner.lock().unwrap().removed.take();
        match taken {
            Ok(Some(mut items)) => {
                // those whose program was told meanwhile come back without buttons
                let i = self.inner.lock().unwrap();
                for n in items.iter_mut().map(|x| &mut x.notification).filter(|n| !i.open.contains_key(&n.id)) {
                    n.actions.clear();
                    n.has_default = false;
                }
                drop(i);
                self.history(|h| h.restore(items, keep));
            }
            Ok(None) => {}
            Err(_) => {
                let mut i = self.inner.lock().unwrap();
                i.prune();
                self.settle(&mut i, 2);
            }
        }
    }

    /// change the history, save it and tell the listeners
    fn history(&self, change: impl FnOnce(&mut History) -> bool) {
        let mut i = self.inner.lock().unwrap();
        if change(&mut i.history) {
            self.saved(&mut i);
            // trimmed or removed entries
            self.settle(&mut i, 2);
        }
    }
}

struct Server {
    core: Arc<Core>,
}

fn hint_u8(h: &HashMap<String, OwnedValue>, k: &str) -> Option<u8> {
    h.get(k)?.downcast_ref::<u8>().ok()
}
fn hint_str(h: &HashMap<String, OwnedValue>, k: &str) -> Option<String> {
    h.get(k)?.downcast_ref::<&str>().ok().map(str::to_owned)
}

/// Screenshots and recordings get buttons that no other program may ask for (its file would go to the trash), so the
/// sender has to be a program of ours: from the folder this one was started from.
async fn ours(conn: &Connection, hdr: &Header<'_>) -> bool {
    let pid = async {
        let bus = zbus::fdo::DBusProxy::new(conn).await.ok()?;
        bus.get_connection_unix_process_id(hdr.sender()?.to_owned().into()).await.ok()
    };
    let Some(pid) = pid.await else { return false };
    let exe = |p: &str| std::fs::read_link(format!("/proc/{p}/exe")).ok();
    let (Some(theirs), Some(mine)) = (exe(&pid.to_string()), exe("self")) else { return false };
    is_ours(&theirs, &mine)
}
fn is_ours(theirs: &Path, mine: &Path) -> bool {
    theirs.parent() == mine.parent() && theirs.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("kvarts-"))
}

/// The picture of a new notification and its size (0 = unknown): what the program sent, else a look at its first file
async fn picture_of(core: &Arc<Core>, hints: &HashMap<String, OwnedValue>, files: &[String]) -> (String, u32, u32) {
    let given = hint_str(hints, "image-path").or_else(|| hint_str(hints, "image_path")).unwrap_or_default();
    let sent = picture::from_hints(hints);
    let file = kvarts_proto::uri::local(&given).or_else(|| files.first().map(Into::into));
    if sent.is_none() && file.is_none() {
        return (given, 0, 0);
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (path, name) = {
        let mut i = core.inner.lock().unwrap();
        let path = i.pictures.join(format!("{}-{next}.png", history::now()));
        let name = path.display().to_string();
        i.coming.push(name.clone());
        (path, name)
    };
    let kept = tokio::task::spawn_blocking(move || {
        let img = sent.or_else(|| picture::from_file(&file?))?;
        picture::keep(img, &path)
    });
    match kept.await.ok().flatten() {
        Some((w, h)) => (name, w, h),
        None => {
            core.inner.lock().unwrap().coming.retain(|x| *x != name);
            (given, 0, 0)
        }
    }
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        // "sound": apps with a sound of their own (Telegram) then send it or ask for silence, instead
        // of playing it themselves on top of ours
        ["sound", "body", "body-markup", "actions", "icon-static", "persistence", "x-kde-urls"].map(String::from).to_vec()
    }
    fn get_server_information(&self) -> (String, String, String, String) {
        ("kvarts-notifyd".into(), "Kvarts".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] hdr: Header<'_>,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let summary = clip(summary, MAX_SUMMARY);
        let body = sanitize_body(&clip(body, MAX_BODY));
        let urgency = hint_u8(&hints, "urgency").unwrap_or(1).min(2);
        let timeout_ms = match (expire_timeout, urgency) {
            (_, 2) => 0,
            (t, _) if t < 0 => ((cfg().timeout * 1000.0).clamp(0.0, MAX_TIMEOUT_MS as f64)) as u32,
            (t, _) => (t as u32).min(MAX_TIMEOUT_MS),
        };
        let kind = match hint_str(&hints, "x-kvarts-kind") {
            Some(k) if ["screenshot", "screenshot-copy", "recording"].contains(&k.as_str()) && ours(conn, &hdr).await => k,
            _ => String::new(),
        };
        let dnd = self.core.inner.lock().unwrap().history.dnd;
        let quiet = urgency < 2 && dnd && (kind.is_empty() || !cfg().shots_dnd);
        let desktop = hint_str(&hints, "desktop-entry").unwrap_or_default();
        let app_id = notify_apps::id(&desktop, &app_name);
        notify_apps::note(app_id, &app_name);
        // event sound (Settings → System sounds); apps can ask for silence or send their own
        if !quiet && !dnd && replaces_id == 0 {
            let c = cfg();
            let system = c.sound && !c.muted.iter().any(|m| m == app_id);
            let ev = sound_of(hints.contains_key("suppress-sound"), hint_str(&hints, "sound-file"), hint_str(&hints, "sound-name"), urgency, system);
            if let Some(ev) = ev.filter(|_| sound_allowed()) {
                if let Ok(mut c) = std::process::Command::new("kvarts-look").args(["play", &ev]).spawn() {
                    std::thread::spawn(move || { let _ = c.wait(); });
                }
            }
        }
        let icon = if !app_icon.is_empty() { app_icon } else { hint_str(&hints, "desktop-entry").unwrap_or_default() };
        let has_default = actions.chunks(2).any(|c| c.len() == 2 && c[0] == "default");
        let actions: Vec<Action> = actions
            .chunks(2)
            .filter(|c| c.len() == 2 && c[0] != "default")
            .take(MAX_ACTIONS)
            .map(|c| Action { key: clip(c[0].clone(), 100), label: clip(c[1].clone(), 100) })
            .collect();
        let files = picture::files(&hints);
        let (mut image, mut image_w, mut image_h) = picture_of(&self.core, &hints, &files).await;
        let mut late = None;
        if let Some(f) = files.first().filter(|_| image.is_empty()).cloned() {
            let mut look = tokio::task::spawn_blocking(move || {
                let t = picture::of_other_file(&f)?;
                let size = picture::size_of(&t).unwrap_or_default();
                Some((f, t, size))
            });
            match tokio::time::timeout(THUMB_WAIT, &mut look).await {
                Ok(done) => if let Ok(Some((_, t, size))) = done { (image, (image_w, image_h)) = (t, size) },
                Err(_) => late = Some(look),
            }
        }
        let flag = |k: &str| hints.get(k).is_some_and(|v| v.downcast_ref::<bool>() == Ok(true) || v.downcast_ref::<i32>().is_ok_and(|x| x != 0));
        // `transient`: the app asks not to keep it (volume steps, "now playing")
        let transient = flag("transient");
        let history = cfg().history;
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        // with buttons and no time of its own it is not over when the popup goes: they stay in the history
        let keep = !transient && expire_timeout <= 0 && (has_default || !actions.is_empty()) && history > 0;
        let open = Open { owner: sender.clone(), keep, resident: flag("resident") };
        let n = {
            let mut i = self.core.inner.lock().unwrap();
            let id = if replaces_id != 0 && i.may_replace(replaces_id, &sender) {
                replaces_id
            } else {
                // an id a program chose itself may be in use
                i.next_id += 1;
                while i.open.contains_key(&i.next_id) {
                    i.next_id += 1;
                }
                i.next_id
            };
            let n = Notification {
                id, app: app_name, icon,
                image, image_w, image_h, files, kind,
                summary, body, actions, has_default, urgency, timeout_ms,
                left_ms: timeout_ms, held: i.held.contains(&id),
                desktop,
            };
            if !quiet {
                match i.list.iter_mut().find(|(x, _)| x.id == id) {
                    Some(slot) => slot.0 = n.clone(),
                    None => {
                        if i.list.len() >= MAX_LIVE {
                            let old = i.list.remove(0).0.id;
                            let _ = self.core.events.send(NotifEvent::Close { id: old });
                        }
                        i.list.push((n.clone(), Clock::default()))
                    }
                }
            }
            // in one go with the list: nothing may find it half there
            i.open.insert(id, open);
            if !transient {
                i.history.add(n.clone(), history::now(), history);
                self.core.saved(&mut i);
            }
            i.coming.retain(|x| *x != n.image);
            // without a popup (Do Not Disturb) and not kept: the app is told now that it is over
            self.core.settle(&mut i, 1);
            i.prune();
            n
        };
        let id = n.id;
        // it may have left while its picture was made
        if !sender.is_empty() && !has_owner(conn, &sender).await {
            self.core.name_gone(&sender);
        }
        if let Some(look) = late {
            let core = self.core.clone();
            tokio::spawn(async move {
                if let Ok(Some((file, thumb, size))) = look.await { core.set_image(id, &file, thumb, size) }
            });
        }
        if !quiet {
            let _ = self.core.events.send(NotifEvent::Notify { notification: n });
            self.core.close_later(id, timeout_ms);
        }
        id
    }

    async fn close_notification(&self, #[zbus(header)] hdr: Header<'_>, id: u32) {
        self.core.close_by(id, hdr.sender().map_or("", |s| s.as_str()));
    }

    #[zbus(signal)]
    async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: String) -> zbus::Result<()>;
}

/// Sends the signals one after another: an action goes before the "closed" that follows it
async fn send_out(conn: Connection, mut out: mpsc::UnboundedReceiver<Out>) {
    while let Some(o) = out.recv().await {
        if let Err(e) = emit(&conn, o).await {
            eprintln!("signal not sent: {e}");
        }
    }
}

async fn emit(conn: &Connection, o: Out) -> zbus::Result<()> {
    let em = SignalEmitter::new(conn, PATH)?;
    match o {
        Out::Closed { id, reason } => Server::notification_closed(&em, id, reason).await,
        Out::Action { to, id, key } => match zbus::names::BusName::try_from(to) {
            Ok(to) => Server::action_invoked(&em.set_destination(to), id, key).await,
            // never to everybody
            Err(_) => Ok(()),
        },
    }
}

async fn has_owner(conn: &Connection, name: &str) -> bool {
    let Ok(name) = zbus::names::BusName::try_from(name) else { return false };
    let Ok(bus) = zbus::fdo::DBusProxy::new(conn).await else { return true };
    bus.name_has_owner(name).await.unwrap_or(true)
}

async fn handle(core: &Arc<Core>, c: NotifCommand) {
    match c {
        NotifCommand::Dismiss { id } => {
            if core.inner.lock().unwrap().listed(id) {
                core.dismiss(id, 2);
            }
        }
        NotifCommand::Invoke { id, action } => core.invoke(id, action),
        NotifCommand::Hold { id, on } => {
            if let Some(ms) = core.hold(id, on) {
                core.close_later(id, ms);
            }
        }
        NotifCommand::Files { id, what } => {
            let Some((files, kind)) = core.inner.lock().unwrap().any().find(|n| n.id == id).map(|n| (n.files.clone(), n.kind.clone())) else { return };
            if files.is_empty() || !may_do(what, &kind) {
                return;
            }
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let cmd = FileCommand::Act { seq: 1, what, paths: files };
                let heard = kvarts_ipc::blocking::call("files", &cmd, Duration::from_secs(2), |e| matches!(e, FileEvent::OpResult { seq: 1, .. }).then_some(()));
                let _ = tx.send(heard.is_some());
            });
            if !rx.await.unwrap_or(false) {
                eprintln!("{what:?}: kvarts-filed does not answer");
                return;
            }
            if what == FileAct::Trash {
                core.history(|h| h.forget(id));
            }
            // after "copy" one may want something else too
            if what != FileAct::Copy && core.inner.lock().unwrap().listed(id) {
                core.dismiss(id, 2);
            }
        }
        NotifCommand::Forget { id } => core.take_out(|x| x.notification.id == id),
        NotifCommand::ClearHistory => core.take_out(|_| true),
        NotifCommand::Undo => core.undo(),
        NotifCommand::Seen => core.history(History::see),
        NotifCommand::SetDnd { on } => {
            core.history(|h| std::mem::replace(&mut h.dnd, on) != on);
            // what is on screen goes away too, critical ones stay; buttons wait in the history
            if on {
                let ids: Vec<u32> = core.inner.lock().unwrap().list.iter().filter(|(n, _)| n.urgency < 2).map(|(n, _)| n.id).collect();
                for id in ids {
                    core.remove(id);
                }
                core.settle(&mut core.inner.lock().unwrap(), 2);
            }
        }
        NotifCommand::DismissAll => {
            let ids: Vec<u32> = core.inner.lock().unwrap().list.iter().map(|(n, _)| n.id).collect();
            for id in ids {
                core.dismiss(id, 2);
            }
        }
    }
}

/// Files named by any program may be looked at and taken; only our own shots and recordings are changed or removed
fn may_do(what: FileAct, kind: &str) -> bool {
    match what {
        FileAct::Reveal | FileAct::Open | FileAct::Copy | FileAct::Shelf => true,
        FileAct::Edit => kind.starts_with("screenshot"),
        FileAct::Save => kind == "screenshot-copy",
        FileAct::Trash => !kind.is_empty(),
        FileAct::Archive => false,
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (events, _) = broadcast::channel(32);
    let history = History::load(history::path());
    // ids go on from the kept ones: a new notification must not take the place of an old entry
    let next_id = history.items.iter().map(|x| x.notification.id).max().unwrap_or(0);
    let (out, out_rx) = mpsc::unbounded_channel();
    let core = Arc::new(Core { inner: Mutex::new(Inner { next_id, history, pictures: picture::folder(), ..Default::default() }), events: events.clone(), out });
    let conn = zbus::connection::Builder::session()?
        .name("org.freedesktop.Notifications")?
        .serve_at(PATH, Server { core: core.clone() })?
        .build()
        .await
        .context("could not own org.freedesktop.Notifications (another notification daemon running?)")?;

    tokio::spawn(send_out(conn.clone(), out_rx));
    // a program that leaves takes its buttons with it
    {
        let core = core.clone();
        let mut names = zbus::fdo::DBusProxy::new(&conn).await?.receive_name_owner_changed().await?;
        tokio::spawn(async move {
            while let Some(s) = names.next().await {
                if let Ok(a) = s.args() {
                    if a.new_owner().is_none() {
                        core.name_gone(a.name().as_str());
                    }
                }
            }
        });
    }

    let (tx, mut rx) = mpsc::unbounded_channel::<NotifCommand>();
    {
        let core = core.clone();
        tokio::spawn(async move {
            while let Some(c) = rx.recv().await {
                handle(&core, c).await;
            }
        });
    }
    let c2 = core.clone();
    let snapshot: kvarts_ipc::Snapshot<NotifEvent> = Arc::new(move || {
        let i = c2.inner.lock().unwrap();
        if kvarts_ipc::alive::probing() {
            return NotifEvent::Snapshot { notifications: Vec::new(), history: Vec::new(), dnd: i.history.dnd };
        }
        NotifEvent::Snapshot { notifications: i.list.iter().map(|x| i.sent(x)).collect(), history: i.history.items.clone(), dnd: i.history.dnd }
    });
    let on_cmd: kvarts_ipc::OnCommand<NotifCommand> = Arc::new(move |c| { let _ = tx.send(c); });
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = term.recv() => {}
        r = kvarts_ipc::serve_guarded("notify", events, snapshot, on_cmd, kvarts_ipc::Guard {
            // every command answers or removes a notification, every event carries one
            command: |_| Some("notifications.read"),
            event: |e, may| may("notifications.read").then_some(e),
        }) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    // whoever still waits for a button is told that there will be none
    let ids: Vec<u32> = core.inner.lock().unwrap().open.keys().copied().collect();
    for id in ids {
        let _ = emit(&conn, Out::Closed { id, reason: 4 }).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_sound_per_notification() {
        let s = |x: &str| Some(x.to_string());
        let of = super::sound_of;
        assert_eq!(of(true, s("/a.ogg"), None, 1, true), None);
        assert_eq!(of(false, s("/a.ogg"), None, 1, false), s("/a.ogg"), "the app's sound is not a system sound");
        assert_eq!(of(false, s("file:///a.ogg"), None, 1, true), s("/a.ogg"));
        assert_eq!(of(false, s("a.ogg"), None, 1, true), s("message-new-instant"));
        assert_eq!(of(false, None, s("bell"), 1, true), s("bell"));
        assert_eq!(of(false, None, None, 2, true), s("dialog-warning"));
        assert_eq!(of(false, None, None, 1, false), None);
    }

    use super::*;

    #[test]
    fn body_keeps_only_simple_markup() {
        assert_eq!(sanitize_body(r#"a <b>bold</b> <img src="file:///etc/passwd"> <a href="x">l</a><br/>z"#), "a <b>bold</b>  l<br>z");
        assert_eq!(sanitize_body("1 < 2"), "1 &lt; 2");
        assert_eq!(sanitize_body(r#"<b onclick="x">t</B>"#), "<b>t</b>");
    }

    #[test]
    fn clip_respects_char_boundaries() {
        assert_eq!(clip("ééé".into(), 3), "é");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn clip_short_and_exact_strings_are_untouched() {
        assert_eq!(clip("abc".into(), 3), "abc");
        assert_eq!(clip("abc".into(), 10), "abc");
        assert_eq!(clip(String::new(), 0), "");
        assert_eq!(clip("abcd".into(), 2), "ab");
    }

    #[test]
    fn clip_backs_off_inside_multibyte_chars() {
        assert_eq!(clip("ééé".into(), 1), "");
        assert_eq!(clip("日本語".into(), 4), "日");
        assert_eq!(clip("a😀".into(), 4), "a");
    }

    #[test]
    fn body_plain_text_passes_through() {
        assert_eq!(sanitize_body("hello world"), "hello world");
        assert_eq!(sanitize_body(""), "");
        assert_eq!(sanitize_body("тест & ok"), "тест & ok");
    }

    #[test]
    fn body_allowed_tags_are_normalised() {
        assert_eq!(sanitize_body("<B>x</B><I>y</I><U>z</U>"), "<b>x</b><i>y</i><u>z</u>");
        assert_eq!(sanitize_body("a<br>b<br/>c<br />d"), "a<br>b<br>c<br>d");
        assert_eq!(sanitize_body(r#"<u class="x" style="y">t</u>"#), "<u>t</u>");
    }

    #[test]
    fn body_closing_br_is_dropped() {
        assert_eq!(sanitize_body("a</br>b"), "ab");
    }

    #[test]
    fn body_dangerous_tags_vanish_but_text_stays() {
        assert_eq!(sanitize_body("<script>alert(1)</script>"), "alert(1)");
        assert_eq!(sanitize_body(r#"<a href="http://x">link</a>"#), "link");
        assert_eq!(sanitize_body(r#"<img src="x"/>t"#), "t");
        assert_eq!(sanitize_body("<font color=red>r</font>"), "r");
    }

    #[test]
    fn body_unterminated_tag_start_is_escaped() {
        assert_eq!(sanitize_body("a < b"), "a &lt; b");
        assert_eq!(sanitize_body("<b"), "&lt;b");
        assert_eq!(sanitize_body("x<"), "x&lt;");
    }

    #[test]
    fn body_tag_like_names_are_not_confused_with_allowed_ones() {
        assert_eq!(sanitize_body("<bb>x</bb>"), "x");
        assert_eq!(sanitize_body("<br2>x"), "x");
        assert_eq!(sanitize_body("<>x"), "x");
    }

    #[test]
    fn body_output_never_has_a_raw_unknown_tag() {
        for input in ["<a><b><c>", "<<b>>", "<<script>>x", "<!-- c -->t", "<?xml?>t"] {
            let out = sanitize_body(input);
            let mut rest = out.as_str();
            while let Some(i) = rest.find('<') {
                let tag: String = rest[i..].chars().take_while(|c| *c != '>').collect();
                assert!(["<b", "<i", "<u", "<br", "</b", "</i", "</u"].iter().any(|t| tag.starts_with(t)), "{input} -> {out}");
                rest = &rest[i + 1..];
            }
        }
    }

    fn core() -> (Core, broadcast::Receiver<NotifEvent>) {
        let (tx, rx) = broadcast::channel(16);
        (Core { inner: Mutex::new(Inner::default()), events: tx, out: mpsc::unbounded_channel().0 }, rx)
    }

    /// a core with a history file of its own and what it says on the bus
    fn bus_core(name: &str) -> (Arc<Core>, mpsc::UnboundedReceiver<Out>) {
        let file = std::env::temp_dir().join(format!("kvarts-notify-{name}-{}/n.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let (out, rx) = mpsc::unbounded_channel();
        let inner = Inner { history: History::load(file), ..Default::default() };
        (Arc::new(Core { inner: Mutex::new(inner), events: broadcast::channel(16).0, out }), rx)
    }
    fn button(id: u32) -> Notification {
        Notification { id, actions: vec![Action { key: "go".into(), label: "Go".into() }], ..Default::default() }
    }
    /// as after `notify`: a popup (or none any more), an entry, and the sender waiting
    fn put(core: &Core, id: u32, owner: &str, popup: bool, keep: bool) {
        let mut i = core.inner.lock().unwrap();
        if popup {
            i.list.push((button(id), Clock::default()));
        }
        i.history.add(button(id), 1, 9);
        i.open.insert(id, Open { owner: owner.into(), keep, resident: false });
    }
    fn said(rx: &mut mpsc::UnboundedReceiver<Out>) -> Vec<Out> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }
    fn buttons(core: &Core, id: u32) -> usize {
        core.inner.lock().unwrap().history.items.iter().find(|x| x.notification.id == id).map_or(0, |x| x.notification.actions.len())
    }
    fn expire(core: &Core, id: u32) {
        assert!(core.remove(id));
        core.settle(&mut core.inner.lock().unwrap(), 1);
    }
    fn pressed(id: u32, to: &str) -> Out {
        Out::Action { to: to.into(), id, key: "go".into() }
    }
    fn closed(id: u32, reason: u32) -> Out {
        Out::Closed { id, reason }
    }

    #[test]
    fn an_expired_popup_stays_open_in_the_history_and_answers_only_its_sender() {
        let (core, mut rx) = bus_core("keep");
        put(&core, 1, ":1.1", true, true);
        put(&core, 2, ":1.2", true, false);
        expire(&core, 1);
        expire(&core, 2);
        // one with a time of its own is over, the other waits
        assert_eq!(said(&mut rx), [closed(2, 1)]);
        assert_eq!((buttons(&core, 1), buttons(&core, 2)), (1, 0));
        core.invoke(1, "other".into());
        core.invoke(2, "go".into());
        assert_eq!(said(&mut rx), [], "neither an unknown key nor a closed one");
        core.invoke(1, "go".into());
        assert_eq!(said(&mut rx), [pressed(1, ":1.1"), closed(1, 2)]);
        assert_eq!(buttons(&core, 1), 0);
        core.invoke(1, "go".into());
        assert_eq!(said(&mut rx), []);
    }

    #[test]
    fn a_resident_one_can_be_pressed_again() {
        let (core, mut rx) = bus_core("resident");
        put(&core, 1, ":1.1", true, true);
        core.inner.lock().unwrap().open.get_mut(&1).unwrap().resident = true;
        core.invoke(1, "go".into());
        core.invoke(1, "go".into());
        assert_eq!(said(&mut rx), [pressed(1, ":1.1"), pressed(1, ":1.1")]);
        assert!(core.inner.lock().unwrap().listed(1));
    }

    #[test]
    fn a_program_closes_and_replaces_only_its_own() {
        let (core, mut rx) = bus_core("own");
        put(&core, 1, ":1.1", false, true);
        core.close_by(1, ":1.2");
        assert_eq!((said(&mut rx), buttons(&core, 1)), (vec![], 1));
        assert!(!core.inner.lock().unwrap().may_replace(1, ":1.2"));
        assert!(core.inner.lock().unwrap().may_replace(1, ":1.1"));
        assert!(core.inner.lock().unwrap().may_replace(77, ":1.2"));
        core.close_by(1, ":1.1");
        assert_eq!((said(&mut rx), buttons(&core, 1)), (vec![closed(1, 3)], 0));
    }

    #[test]
    fn a_program_that_left_takes_its_buttons_with_it() {
        let (core, mut rx) = bus_core("gone");
        put(&core, 1, ":1.1", false, true);
        put(&core, 2, ":1.2", false, true);
        core.name_gone(":1.1");
        assert_eq!((buttons(&core, 1), buttons(&core, 2)), (0, 1));
        core.invoke(1, "go".into());
        assert_eq!(said(&mut rx), []);
    }

    #[tokio::test]
    async fn a_cleared_history_is_closed_only_when_it_cannot_come_back() {
        let (core, mut rx) = bus_core("undo");
        put(&core, 1, ":1.1", false, true);
        core.take_out(|_| true);
        assert_eq!(said(&mut rx), []);
        core.undo();
        assert_eq!((said(&mut rx), buttons(&core, 1)), (vec![], 1));
        // the next removal ends the one before it
        core.take_out(|_| true);
        put(&core, 2, ":1.1", false, true);
        core.take_out(|_| true);
        assert_eq!(said(&mut rx), [closed(1, 2)]);
        // one the program withdrew meanwhile comes back without buttons
        core.close_by(2, ":1.1");
        core.undo();
        assert_eq!((said(&mut rx), buttons(&core, 2)), (vec![closed(2, 3)], 0));
    }

    #[test]
    fn an_entry_that_leaves_the_history_by_itself_is_closed() {
        let (core, mut rx) = bus_core("trim");
        put(&core, 1, ":1.1", false, true);
        core.history(|h| {
            h.add(button(2), 2, 1);
            true
        });
        assert_eq!(said(&mut rx), [closed(1, 2)]);
    }

    #[test]
    fn after_a_restart_the_history_has_no_buttons() {
        let (core, _rx) = bus_core("restart");
        let file = std::env::temp_dir().join(format!("kvarts-notify-restart-{}/n.json", std::process::id()));
        core.history(|h| {
            h.add(Notification { has_default: true, ..button(1) }, 1, 9);
            true
        });
        let h = History::load(file);
        assert!(h.items[0].notification.actions.is_empty() && !h.items[0].notification.has_default);
    }

    #[test]
    fn a_stranger_cannot_have_files_changed() {
        assert!(may_do(FileAct::Reveal, "") && may_do(FileAct::Trash, "recording") && may_do(FileAct::Save, "screenshot-copy"));
        assert!(!may_do(FileAct::Trash, "") && !may_do(FileAct::Edit, "recording") && !may_do(FileAct::Save, "screenshot"));
        let mine = Path::new("/usr/bin/kvarts-notifyd");
        assert!(is_ours(Path::new("/usr/bin/kvarts-wmd (deleted)"), mine));
        assert!(!is_ours(Path::new("/usr/bin/bash"), mine) && !is_ours(Path::new("/tmp/kvarts-wmd"), mine));
    }

    #[test]
    fn remove_reports_and_announces_only_when_it_existed() {
        let (core, mut rx) = core();
        core.inner.lock().unwrap().list.push((Notification { id: 3, ..Default::default() }, Clock::default()));
        assert!(!core.remove(4));
        assert!(rx.try_recv().is_err());
        assert!(core.remove(3));
        assert!(matches!(rx.try_recv(), Ok(NotifEvent::Close { id: 3 })));
        assert!(!core.remove(3));
    }

    #[test]
    fn the_pointer_stops_the_time_and_it_goes_on_from_there() {
        let (core, mut rx) = core();
        let put = |id, timeout_ms, left: u32| {
            let until = (timeout_ms > 0).then(|| std::time::Instant::now() + Duration::from_millis(left as u64));
            core.inner.lock().unwrap().list.push((Notification { id, timeout_ms, ..Default::default() }, Clock { gen_: 1, until, left_ms: 0 }));
        };
        put(1, 60_000, 50_000);
        put(2, 6000, 10);
        put(3, 800, 10);
        put(4, 0, 0);
        assert_eq!(core.hold(1, true), None);
        let Ok(NotifEvent::Time { id: 1, left_ms, held: true }) = rx.try_recv() else { panic!() };
        assert!((49_000..=50_000).contains(&left_ms));
        assert_eq!(core.hold(1, false), Some(left_ms));
        // nearly over: enough is given to look away, but never more than it had
        for (id, left) in [(2, AFTER_HOLD_MS), (3, 800)] {
            core.hold(id, true);
            assert_eq!(core.hold(id, false), Some(left));
        }
        while rx.try_recv().is_ok() {}
        // one that stays, one that is not held, one that is gone
        assert_eq!((core.hold(4, true), core.hold(4, false), core.hold(9, true)), (None, None, None));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn history_change_is_broadcast_only_when_it_changed_something() {
        let dir = std::env::temp_dir().join(format!("kvarts-notify-core-{}", std::process::id()));
        let (core, mut rx) = core();
        core.inner.lock().unwrap().history = History::load(dir.join("n.json"));
        core.history(|_| false);
        assert!(rx.try_recv().is_err());
        core.history(|h| {
            h.add(Notification { id: 1, ..Default::default() }, 1, 5);
            h.dnd = true;
            true
        });
        match rx.try_recv() {
            Ok(NotifEvent::History { history, dnd }) => assert!(dnd && history.len() == 1),
            e => panic!("{e:?}"),
        }
        assert!(dir.join("n.json").exists(), "saved");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn limits_are_sane() {
        assert!(MAX_SUMMARY < MAX_BODY);
        assert!(MAX_LIVE > 0 && MAX_ACTIONS > 0 && MAX_TIMEOUT_MS >= 1000);
    }
}
