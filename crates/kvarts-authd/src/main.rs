//! kvarts-authd — the session's polkit agent.
//! polkitd (system bus) -> here -> `auth.sock` (the `polkit` slot draws the window) -> polkit's helper.
//!
//! * Requests are **queued**: one window at a time, none is lost when another arrives.
//! * The helper (which runs PAM) is started only when the user has answered, so closing the window is not a
//!   failed login (`pam_faillock` counts a conversation that was cut off).
//! * Only the process of the `polkit` slot may connect to `auth.sock`; the password is never logged or sent on
//!   anywhere but to the helper, which reports the success to polkitd itself.
mod helper;
mod keys;
mod program;
mod users;

use anyhow::{Context, Result};
use futures_util::StreamExt;
use kvarts_proto::{AuthCommand, AuthEvent, AuthRequest};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::{broadcast, mpsc, watch};
use zbus::zvariant::{OwnedValue, Value};

const OBJECT: &str = "/org/kvarts/PolkitAgent";
const POLKIT: &str = "org.freedesktop.PolicyKit1";

/// what the window sends to the request on screen
pub enum Input {
    Answer(String),
    User(usize),
}

#[derive(Default)]
struct State {
    next_id: u64,
    /// every request polkitd waits for, by cookie: `true` = cancel it
    pending: HashMap<String, watch::Sender<bool>>,
    /// the one on screen
    current: Option<Current>,
}

struct Current {
    view: AuthRequest,
    cookie: String,
    input: mpsc::UnboundedSender<Input>,
}

pub struct Core {
    st: Mutex<State>,
    events: broadcast::Sender<AuthEvent>,
    /// held by the request on screen; tokio's mutex is fair, so the others come in the order they arrived
    turn: tokio::sync::Mutex<()>,
}

impl Core {
    fn new() -> Arc<Core> {
        Arc::new(Core { st: Default::default(), events: broadcast::channel(16).0, turn: Default::default() })
    }

    fn snapshot(&self) -> AuthEvent {
        AuthEvent::Snapshot { request: self.st.lock().unwrap().current.as_ref().map(|c| c.view.clone()) }
    }

    /// a password is being asked for
    fn asking(&self) -> bool {
        self.st.lock().unwrap().current.is_some()
    }

    fn publish(&self) {
        let _ = self.events.send(self.snapshot());
    }

    /// change what the window shows
    fn show(&self, f: impl FnOnce(&mut AuthRequest)) {
        if let Some(c) = self.st.lock().unwrap().current.as_mut() {
            f(&mut c.view);
        }
        self.publish();
    }

    fn command(&self, c: AuthCommand) {
        let st = self.st.lock().unwrap();
        let Some(cur) = st.current.as_ref() else { return };
        // an answer to a request that is gone must not reach the next one
        match c {
            AuthCommand::Submit { id, text } if id == cur.view.id && cur.view.waiting => {
                let _ = cur.input.send(Input::Answer(text));
            }
            AuthCommand::SelectUser { id, user } if id == cur.view.id && user < cur.view.users.len() => {
                let _ = cur.input.send(Input::User(user));
            }
            AuthCommand::Cancel { id } if id == cur.view.id => {
                if let Some(t) = st.pending.get(&cur.cookie) {
                    let _ = t.send(true);
                }
            }
            _ => {}
        }
    }

    /// one request from polkitd, from queueing to the end; `false` = it was cancelled
    async fn request(self: &Arc<Self>, req: helper::Request) -> bool {
        let (cancel, mut cancelled) = watch::channel(false);
        self.st.lock().unwrap().pending.insert(req.cookie.clone(), cancel);
        let cookie = req.cookie.clone();
        let done = tokio::select! {
            _ = self.on_screen(req) => true,
            _ = cancelled.wait_for(|c| *c) => false,
        };
        // dropping `on_screen` closed the helper and freed the turn; take the window down
        let mut st = self.st.lock().unwrap();
        st.pending.remove(&cookie);
        if st.current.as_ref().is_some_and(|c| c.cookie == cookie) {
            st.current = None;
            drop(st);
            self.publish();
        }
        done
    }

    /// wait for the turn, then ask until the helper accepts an answer
    async fn on_screen(self: &Arc<Self>, req: helper::Request) {
        let _turn = self.turn.lock().await;
        let (input, mut rx) = mpsc::unbounded_channel();
        let mut user = 0;
        {
            let mut st = self.st.lock().unwrap();
            st.next_id += 1;
            let view = AuthRequest {
                id: st.next_id,
                message: req.message.clone(),
                action: req.action.clone(),
                icon: req.icon.clone(),
                users: req.users.iter().map(|u| u.label.clone()).collect(),
                program: req.program.name.clone(),
                program_path: req.program.path.clone(),
                program_icon: req.program.icon.clone(),
                program_installed: req.program.installed,
                user,
                secret: true,
                ..Default::default()
            };
            st.current = Some(Current { view, cookie: req.cookie.clone(), input });
        }
        loop {
            self.show(|v| {
                v.prompt = "Password".into();
                v.secret = true;
                v.waiting = true;
            });
            let answer = match rx.recv().await {
                Some(Input::Answer(a)) => a,
                Some(Input::User(i)) => {
                    user = i;
                    self.show(|v| {
                        v.user = i;
                        v.failed = false;
                        v.info.clear();
                        v.detail.clear();
                    });
                    continue;
                }
                None => return,
            };
            self.show(|v| {
                v.waiting = false;
                v.failed = false;
                v.info.clear();
                v.detail.clear();
            });
            match helper::authenticate(self, &req.users[user].name, &req.cookie, answer, &mut rx).await {
                Ok(true) => return,
                Ok(false) => self.show(|v| v.failed = true),
                Err(e) => {
                    eprintln!("kvarts-authd: {e:#}");
                    let user = &req.users[user].name;
                    self.show(|v| {
                        v.failed = true;
                        v.info = tr("The system could not check the password.");
                        v.detail = format!("polkit-agent-helper-1 {user}: {e:#}");
                    });
                }
            }
        }
    }
}

/// the user's language, if configd wrote a catalog
fn tr(s: &str) -> String {
    let text = std::fs::read_to_string(kvarts_ipc::runtime_dir().join("i18n.json")).unwrap_or_default();
    let dict: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    dict["messages"][s].as_str().unwrap_or(s).to_string()
}

// ---- the bus -----------------------------------------------------------------------------

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    Cancelled(String),
    Failed(String),
}

struct Agent(Arc<Core>);

/// only polkitd may ask: a window that anyone can open is a window that anyone can fake
async fn from_polkit(conn: &zbus::Connection, header: &zbus::message::Header<'_>) -> Result<(), Error> {
    let owner = zbus::fdo::DBusProxy::new(conn).await?.get_name_owner(POLKIT.try_into().map_err(zbus::Error::from)?).await.map_err(zbus::Error::from)?;
    match header.sender() {
        Some(s) if s.as_str() == owner.as_str() => Ok(()),
        _ => Err(Error::Failed("only polkit may ask".into())),
    }
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
        #[zbus(connection)] conn: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> Result<(), Error> {
        from_polkit(conn, &header).await?;
        let uids: Vec<u32> = identities.iter().filter(|(kind, _)| kind == "unix-user").filter_map(|(_, d)| d.get("uid").and_then(|v| u32::try_from(v).ok())).collect();
        let users = users::lookup(&uids);
        if users.is_empty() {
            return Err(Error::Failed("no user can authenticate".into()));
        }
        let program = program::pid_of(&details).map(program::of).unwrap_or_default();
        let req = helper::Request { action: action_id, message, icon: icon_name, cookie, users, program };
        if self.0.request(req).await { Ok(()) } else { Err(Error::Cancelled("cancelled".into())) }
    }

    async fn cancel_authentication(&self, cookie: String, #[zbus(connection)] conn: &zbus::Connection, #[zbus(header)] header: zbus::message::Header<'_>) -> Result<(), Error> {
        from_polkit(conn, &header).await?;
        if let Some(t) = self.0.st.lock().unwrap().pending.get(&cookie) {
            let _ = t.send(true);
        }
        Ok(())
    }
}

/// the logind session this agent answers for: the session script imports it, else the user's graphical one
async fn session_id(conn: &zbus::Connection) -> Result<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        if !id.is_empty() {
            return Ok(id);
        }
    }
    let user = zbus::Proxy::new(conn, "org.freedesktop.login1", "/org/freedesktop/login1/user/self", "org.freedesktop.login1.User").await?;
    let (id, _): (String, zbus::zvariant::OwnedObjectPath) = user.get_property("Display").await?;
    anyhow::ensure!(!id.is_empty(), "no graphical session");
    Ok(id)
}

async fn register(conn: &zbus::Connection) -> Result<()> {
    let session = session_id(conn).await?;
    let subject = ("unix-session", HashMap::from([("session-id", Value::from(session.as_str()))]));
    let locale = std::env::var("LANG").ok().filter(|l| !l.is_empty()).unwrap_or_else(|| "en_US.UTF-8".into());
    conn.call_method(Some(POLKIT), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "RegisterAuthenticationAgent", &(subject, locale.as_str(), OBJECT))
        .await
        .context("another agent may hold the session")?;
    eprintln!("kvarts-authd: agent of session {session}");
    Ok(())
}

/// register now, and again whenever polkitd restarts
async fn keep_registered(conn: zbus::Connection) -> Result<()> {
    let bus = zbus::fdo::DBusProxy::new(&conn).await?;
    // only polkit's name: a stream of every name change that is read late blocks the whole connection
    let mut owners = bus.receive_name_owner_changed_with_args(&[(0, POLKIT)]).await?;
    loop {
        while let Err(e) = register(&conn).await {
            eprintln!("kvarts-authd: cannot register: {e:#}");
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
        // wait for a new owner
        loop {
            let Some(change) = owners.next().await else { return Ok(()) };
            if change.args().is_ok_and(|a| a.new_owner().is_some()) {
                break;
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let core = Core::new();
    let conn = zbus::connection::Builder::system()?.serve_at(OBJECT, Agent(core.clone()))?.build().await?;
    let k = core.clone();
    tokio::spawn(async move { keys::follow(&k).await });
    let (c, d) = (core.clone(), core.clone());
    let snapshot: kvarts_ipc::Snapshot<AuthEvent> = Arc::new(move || c.snapshot());
    let on_cmd: kvarts_ipc::OnCommand<AuthCommand> = Arc::new(move |cmd| d.command(cmd));
    tokio::select! {
        r = kvarts_ipc::serve_only_slot("auth", "polkit", core.events.clone(), snapshot, on_cmd) => r?,
        r = keep_registered(conn) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(cookie: &str) -> helper::Request {
        helper::Request { action: "a".into(), message: cookie.into(), icon: String::new(), cookie: cookie.into(), users: vec![users::User { name: "u".into(), label: "U".into() }], program: Default::default() }
    }

    fn shown(c: &Core) -> Option<AuthRequest> {
        let AuthEvent::Snapshot { request } = c.snapshot();
        request
    }

    async fn settle() {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }

    /// a second request waits for the first and neither is lost; cancel ends only the one it names
    #[tokio::test]
    async fn requests_queue_up() {
        let core = Core::new();
        let a = tokio::spawn({ let c = core.clone(); async move { c.request(req("one")).await } });
        settle().await;
        let b = tokio::spawn({ let c = core.clone(); async move { c.request(req("two")).await } });
        settle().await;
        let first = shown(&core).unwrap();
        assert_eq!(first.message, "one");
        assert!(first.waiting);
        core.command(AuthCommand::Cancel { id: first.id });
        assert!(!a.await.unwrap());
        settle().await;
        let second = shown(&core).unwrap();
        assert_eq!(second.message, "two");
        // a late click on the first window changes nothing
        core.command(AuthCommand::Cancel { id: first.id });
        settle().await;
        assert!(shown(&core).is_some());
        core.command(AuthCommand::Cancel { id: second.id });
        assert!(!b.await.unwrap());
        assert!(shown(&core).is_none());
    }

    fn with_users(cookie: &str, n: usize) -> helper::Request {
        let users = (0..n).map(|i| users::User { name: format!("u{i}"), label: format!("User {i}") }).collect();
        helper::Request { action: "org.x.act".into(), message: format!("msg {cookie}"), icon: "dialog-password".into(), cookie: cookie.into(), users, program: Default::default() }
    }

    #[test]
    fn nothing_is_shown_while_idle_and_commands_are_harmless() {
        let core = Core::new();
        assert!(shown(&core).is_none());
        core.command(AuthCommand::Cancel { id: 1 });
        core.command(AuthCommand::Submit { id: 1, text: "x".into() });
        core.command(AuthCommand::SelectUser { id: 1, user: 0 });
        assert!(shown(&core).is_none());
    }

    #[tokio::test]
    async fn the_window_describes_the_request() {
        let core = Core::new();
        let c = core.clone();
        let t = tokio::spawn(async move { c.request(with_users("k", 2)).await });
        settle().await;
        let v = shown(&core).unwrap();
        assert_eq!(v.message, "msg k");
        assert_eq!(v.action, "org.x.act");
        assert_eq!(v.icon, "dialog-password");
        assert_eq!(v.users, vec!["User 0", "User 1"]);
        assert_eq!(v.user, 0);
        assert!(v.secret && v.waiting && !v.failed);
        assert_eq!(v.prompt, "Password");
        core.command(AuthCommand::Cancel { id: v.id });
        assert!(!t.await.unwrap());
    }

    #[tokio::test]
    async fn selecting_a_user_switches_and_out_of_range_is_ignored() {
        let core = Core::new();
        let c = core.clone();
        let t = tokio::spawn(async move { c.request(with_users("k", 2)).await });
        settle().await;
        let id = shown(&core).unwrap().id;
        core.command(AuthCommand::SelectUser { id, user: 1 });
        settle().await;
        assert_eq!(shown(&core).unwrap().user, 1);
        core.command(AuthCommand::SelectUser { id, user: 2 });
        core.command(AuthCommand::SelectUser { id, user: usize::MAX });
        settle().await;
        assert_eq!(shown(&core).unwrap().user, 1);
        core.command(AuthCommand::SelectUser { id: id + 1, user: 0 });
        settle().await;
        assert_eq!(shown(&core).unwrap().user, 1, "an old window's click is ignored");
        core.command(AuthCommand::Cancel { id });
        t.await.unwrap();
    }

    #[tokio::test]
    async fn an_answer_for_another_request_is_not_taken() {
        let core = Core::new();
        let c = core.clone();
        let t = tokio::spawn(async move { c.request(with_users("k", 1)).await });
        settle().await;
        let v = shown(&core).unwrap();
        core.command(AuthCommand::Submit { id: v.id + 7, text: "pw".into() });
        settle().await;
        let after = shown(&core).unwrap();
        assert!(after.waiting && !after.failed, "still waiting for the right answer");
        core.command(AuthCommand::Cancel { id: v.id });
        t.await.unwrap();
    }

    #[tokio::test]
    async fn request_ids_grow_and_the_window_goes_away_after_cancel() {
        let core = Core::new();
        let mut ids = vec![];
        for k in ["a", "b", "c"] {
            let c = core.clone();
            let t = tokio::spawn(async move { c.request(with_users(k, 1)).await });
            settle().await;
            let v = shown(&core).unwrap();
            ids.push(v.id);
            core.command(AuthCommand::Cancel { id: v.id });
            assert!(!t.await.unwrap());
            assert!(shown(&core).is_none());
        }
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");
    }

    #[tokio::test]
    async fn every_change_is_published_to_listeners() {
        let core = Core::new();
        let mut rx = core.events.subscribe();
        let c = core.clone();
        let t = tokio::spawn(async move { c.request(with_users("k", 1)).await });
        settle().await;
        let mut last = None;
        while let Ok(e) = rx.try_recv() {
            last = Some(e);
        }
        let AuthEvent::Snapshot { request } = last.expect("something was published");
        let id = request.expect("the window is up").id;
        core.command(AuthCommand::Cancel { id });
        t.await.unwrap();
        let AuthEvent::Snapshot { request } = rx.try_recv().unwrap_or_else(|_| core.snapshot());
        let _ = request;
        assert!(shown(&core).is_none());
    }
}
