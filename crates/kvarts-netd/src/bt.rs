//! Bluetooth for the panel's applet and the Settings page (bt.sock): what BlueZ knows, and the pairing agent.
//! It reads by polling: often while the menu is open (`Watch`), seldom otherwise, and not at all with nobody listening.
use anyhow::{bail, Result};
use futures_util::StreamExt;
use kvarts_proto::{BtAsk, BtCommand, BtDevice, BtEvent, BtState};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, mpsc, oneshot, Notify};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const AGENT_PATH: &str = "/org/kvarts/bluetooth/agent";
const SCAN: Duration = Duration::from_secs(30);

type Props = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Props>>;

fn get<T: TryFrom<OwnedValue>>(p: &Props, key: &str) -> Option<T> {
    p.get(key).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok())
}

fn text(p: &Props, key: &str) -> String {
    get::<String>(p, key).unwrap_or_default()
}

fn flag(p: &Props, key: &str) -> bool {
    get::<bool>(p, key).unwrap_or(false)
}

/// the first adapter, with its properties
fn adapter(objects: &Objects) -> Option<(&str, &Props)> {
    objects.iter().filter_map(|(path, i)| Some((path.as_str(), i.get(ADAPTER)?))).min_by_key(|(path, _)| *path)
}

/// Devices worth a row: connected first, then paired, then the rest, by name.
/// A stranger that told no name (a beacon, somebody's watch) is left out.
fn devices(objects: &Objects, busy: &HashSet<String>) -> Vec<BtDevice> {
    let mut list: Vec<BtDevice> = objects
        .values()
        .filter_map(|i| {
            let p = i.get(DEVICE)?;
            let (address, paired, connected) = (text(p, "Address"), flag(p, "Paired"), flag(p, "Connected"));
            if !paired && !connected && text(p, "Name").is_empty() {
                return None;
            }
            Some(BtDevice {
                busy: busy.contains(&address),
                name: Some(text(p, "Alias")).filter(|n| !n.is_empty()).unwrap_or_else(|| address.clone()),
                icon: text(p, "Icon"),
                battery: i.get(BATTERY).and_then(|b| get::<u8>(b, "Percentage")),
                address,
                paired,
                connected,
            })
        })
        .collect();
    list.sort_by_key(|d| (!d.connected, !d.paired, d.name.to_lowercase(), d.address.clone()));
    list
}

#[derive(Default)]
struct Mem {
    watched: Option<Instant>,
    /// until when the discovery we started goes on
    scan_until: Option<Instant>,
    busy: HashSet<String>,
    ask: Option<BtAsk>,
    /// who waits for the answer to `ask`: Some(code) = yes
    reply: Option<oneshot::Sender<Option<String>>>,
    error: String,
    error_name: String,
    error_detail: String,
}

pub struct Bt {
    bus: zbus::Connection,
    state: Mutex<BtState>,
    mem: Mutex<Mem>,
    events: broadcast::Sender<BtEvent>,
    again: Notify,
}

impl Bt {
    /// None: BlueZ is not there
    async fn objects(&self) -> Option<Objects> {
        let r = self.bus.call_method(Some(BLUEZ), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await;
        r.ok()?.body().deserialize().ok()
    }

    async fn call(&self, path: &str, iface: &str, method: &str) -> zbus::Result<()> {
        self.bus.call_method(Some(BLUEZ), path, Some(iface), method, &()).await.map(|_| ())
    }

    async fn set(&self, path: &str, iface: &str, name: &str, value: bool) -> zbus::Result<()> {
        let args = (iface, name, Value::from(value));
        self.bus.call_method(Some(BLUEZ), path, Some("org.freedesktop.DBus.Properties"), "Set", &args).await.map(|_| ())
    }

    async fn set_u32(&self, path: &str, iface: &str, name: &str, value: u32) -> zbus::Result<()> {
        let args = (iface, name, Value::from(value));
        self.bus.call_method(Some(BLUEZ), path, Some("org.freedesktop.DBus.Properties"), "Set", &args).await.map(|_| ())
    }

    async fn read(&self) -> BtState {
        let objects = self.objects().await;
        let mem = self.mem.lock().unwrap();
        let mut state = BtState {
            ask: mem.ask.clone(),
            error: mem.error.clone(),
            error_name: mem.error_name.clone(),
            error_detail: mem.error_detail.clone(),
            ..Default::default()
        };
        let Some(objects) = objects else { return state };
        let Some((_, a)) = adapter(&objects) else { return state };
        state.available = true;
        state.powered = flag(a, "Powered");
        state.scanning = state.powered && flag(a, "Discovering");
        state.discoverable = state.powered && flag(a, "Discoverable");
        state.adapter_name = Some(text(a, "Alias")).filter(|s| !s.is_empty()).unwrap_or_else(|| text(a, "Name"));
        state.adapter_address = text(a, "Address");
        if state.powered {
            state.devices = devices(&objects, &mem.busy);
        }
        state
    }

    async fn adapter_path(&self) -> Result<String> {
        match self.objects().await.as_ref().and_then(adapter) {
            Some((path, _)) => Ok(path.to_string()),
            None => bail!("no adapter"),
        }
    }

    /// the object path and properties of a device by its address
    async fn device(&self, address: &str) -> Result<(String, Props)> {
        let objects = self.objects().await.unwrap_or_default();
        for (path, mut i) in objects {
            if let Some(p) = i.remove(DEVICE) {
                if text(&p, "Address").eq_ignore_ascii_case(address) {
                    return Ok((path.to_string(), p));
                }
            }
        }
        bail!("no such device: {address}")
    }

    async fn power(&self, on: bool) -> Result<()> {
        let path = self.adapter_path().await?;
        if on && self.set(&path, ADAPTER, "Powered", true).await.is_err() {
            // switched off by rfkill (a key, airplane mode): lift that first
            let _ = tokio::process::Command::new("rfkill").args(["unblock", "bluetooth"]).status().await;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.set(&path, ADAPTER, "Powered", on).await?;
        if !on {
            // discovery ends with the power
            let mut mem = self.mem.lock().unwrap();
            mem.scan_until = None;
            mem.error.clear();
            mem.error_name.clear();
            mem.error_detail.clear();
        }
        Ok(())
    }

    async fn discoverable(&self, on: bool) -> Result<()> {
        let path = self.adapter_path().await?;
        if on {
            let _ = self.set_u32(&path, ADAPTER, "DiscoverableTimeout", 180).await;
        }
        self.set(&path, ADAPTER, "Discoverable", on).await?;
        Ok(())
    }

    async fn scan(&self, on: bool) -> Result<()> {
        let path = self.adapter_path().await?;
        let ours = self.mem.lock().unwrap().scan_until.is_some();
        if on {
            if !ours {
                self.call(&path, ADAPTER, "StartDiscovery").await?;
            }
            self.mem.lock().unwrap().scan_until = Some(Instant::now() + SCAN);
        } else if ours {
            self.mem.lock().unwrap().scan_until = None;
            // fails when the adapter was switched off meanwhile: discovery is over then anyway
            let _ = self.call(&path, ADAPTER, "StopDiscovery").await;
        }
        Ok(())
    }

    async fn pair_and_connect(&self, path: &str, props: &Props) -> Result<()> {
        if !flag(props, "Paired") {
            self.call(path, DEVICE, "Pair").await?;
            // or it asks again each time it comes back
            self.set(path, DEVICE, "Trusted", true).await?;
        }
        self.call(path, DEVICE, "Connect").await?;
        Ok(())
    }

    async fn connect(&self, address: &str) -> Result<()> {
        let (path, props) = self.device(address).await?;
        {
            let mut mem = self.mem.lock().unwrap();
            if !mem.busy.insert(address.to_string()) {
                return Ok(());
            }
            mem.error.clear();
            mem.error_name.clear();
            mem.error_detail.clear();
        }
        self.again.notify_one();
        let done = self.pair_and_connect(&path, &props).await;
        let mut mem = self.mem.lock().unwrap();
        mem.busy.remove(address);
        if mem.ask.as_ref().is_some_and(|a| a.address == address) {
            (mem.ask, mem.reply) = (None, None);
        }
        if let Err(e) = &done {
            mem.error = "failed".into();
            mem.error_name = text(&props, "Alias");
            mem.error_detail = e.to_string().chars().take(160).collect();
        }
        done
    }

    async fn disconnect(&self, address: &str) -> Result<()> {
        let (path, _) = self.device(address).await?;
        if self.mem.lock().unwrap().busy.contains(address) {
            let _ = self.call(&path, DEVICE, "CancelPairing").await;
        }
        self.call(&path, DEVICE, "Disconnect").await?;
        Ok(())
    }

    async fn forget(&self, address: &str) -> Result<()> {
        let (path, _) = self.device(address).await?;
        let adapter = self.adapter_path().await?;
        self.bus.call_method(Some(BLUEZ), adapter.as_str(), Some(ADAPTER), "RemoveDevice", &(ObjectPath::try_from(path)?,)).await?;
        Ok(())
    }

    fn answer(&self, ok: bool, code: String) {
        let mut mem = self.mem.lock().unwrap();
        let reply = mem.reply.take();
        let shown = mem.ask.take();
        drop(mem);
        match (reply, shown) {
            (Some(r), _) => {
                let _ = r.send(ok.then_some(code));
            }
            // a code on the screen and "cancel": give the pairing up
            (None, Some(a)) if !ok => {
                let bus = self.bus.clone();
                let objects = self.bus.clone();
                tokio::spawn(async move {
                    let r = objects.call_method(Some(BLUEZ), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await;
                    let all: Objects = r.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or_default();
                    if let Some((path, _)) = all.iter().find(|(_, i)| i.get(DEVICE).is_some_and(|p| text(p, "Address") == a.address)) {
                        let _ = bus.call_method(Some(BLUEZ), path.as_str(), Some(DEVICE), "CancelPairing", &()).await;
                    }
                });
            }
            _ => {}
        }
    }

    async fn handle(&self, cmd: BtCommand) {
        let (address, done) = match cmd {
            BtCommand::Watch => {
                let mut mem = self.mem.lock().unwrap();
                let fresh = mem.watched.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
                mem.watched = Some(Instant::now());
                drop(mem);
                if fresh {
                    self.again.notify_one();
                }
                return;
            }
            BtCommand::Answer { ok, code } => {
                self.answer(ok, code);
                self.again.notify_one();
                return;
            }
            BtCommand::Power { on } => (String::new(), self.power(on).await),
            BtCommand::Discoverable { on } => (String::new(), self.discoverable(on).await),
            BtCommand::Scan { on } => (String::new(), self.scan(on).await),
            BtCommand::Connect { address } => {
                let r = self.connect(&address).await;
                (address, r)
            }
            BtCommand::Disconnect { address } => {
                let r = self.disconnect(&address).await;
                (address, r)
            }
            BtCommand::Forget { address } => {
                let r = self.forget(&address).await;
                (address, r)
            }
            BtCommand::ClearError => {
                let mut mem = self.mem.lock().unwrap();
                mem.error.clear();
                mem.error_name.clear();
                mem.error_detail.clear();
                self.again.notify_one();
                return;
            }
        };
        let error = done.err().map(|e| e.to_string()).unwrap_or_default();
        if !error.is_empty() {
            crate::log(format!("bluetooth: {error}"));
        }
        let _ = self.events.send(BtEvent::Done { address, ok: error.is_empty(), error });
        self.again.notify_one();
    }

    async fn poll(self: Arc<Self>) {
        loop {
            let (watched, expired) = {
                let mem = self.mem.lock().unwrap();
                let watched = mem.watched.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) || !mem.busy.is_empty() || mem.scan_until.is_some();
                (watched, mem.scan_until.is_some_and(|t| t < Instant::now()))
            };
            if expired {
                let _ = self.scan(false).await;
            }
            if self.events.receiver_count() > 0 {
                let state = self.read().await;
                let changed = {
                    let mut old = self.state.lock().unwrap();
                    let changed = *old != state;
                    *old = state.clone();
                    changed
                };
                if changed {
                    let _ = self.events.send(BtEvent::Snapshot { state });
                }
            }
            let wait = Duration::from_millis(if watched { 1000 } else { 5000 });
            tokio::select! { _ = tokio::time::sleep(wait) => {} _ = self.again.notified() => {} }
        }
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum Refused {
    #[zbus(error)]
    ZBus(zbus::Error),
    Rejected(String),
}

fn refused() -> Refused {
    Refused::Rejected("refused".into())
}

/// org.bluez.Agent1: BlueZ asks it whatever a pairing needs from the person
struct Agent(Arc<Bt>);

impl Agent {
    async fn who(&self, device: &ObjectPath<'_>) -> (String, String, bool) {
        let objects = self.0.objects().await.unwrap_or_default();
        let p = objects.iter().find(|(path, _)| path.as_str() == device.as_str()).and_then(|(_, i)| i.get(DEVICE));
        p.map(|p| (text(p, "Address"), text(p, "Alias"), flag(p, "Paired"))).unwrap_or_default()
    }

    /// put a question on the screen and wait a minute for the answer
    async fn ask(&self, address: String, name: String, kind: &str, code: String) -> Result<String, Refused> {
        // nobody could answer
        if self.0.events.receiver_count() == 0 {
            return Err(refused());
        }
        let (tx, rx) = oneshot::channel();
        let asked = (kind.to_string(), name.clone(), code.clone());
        let unseen = {
            let mut mem = self.0.mem.lock().unwrap();
            mem.ask = Some(BtAsk { address, name: name.clone(), kind: kind.into(), code });
            mem.reply = Some(tx);
            mem.watched.is_none_or(|t| t.elapsed() > Duration::from_secs(5))
        };
        self.0.again.notify_one();
        let answered = async {
            if !unseen {
                return rx.await;
            }
            let (kind, name, code) = asked;
            tokio::pin!(rx);
            tokio::select! {
                r = &mut rx => r,
                // a button of the notification; a notification nobody presses ends nothing
                Some(yes) = notify(&kind, &name, &code) => Ok(yes.then(String::new)),
            }
        };
        let answer = tokio::time::timeout(Duration::from_secs(60), answered).await;
        // the question is over, unless another one took its place
        {
            let mut mem = self.0.mem.lock().unwrap();
            if mem.reply.as_ref().is_some_and(|t| t.is_closed()) {
                (mem.ask, mem.reply) = (None, None);
            }
        }
        self.0.again.notify_one();
        answer.ok().and_then(|r| r.ok()).flatten().ok_or_else(refused)
    }

    fn show(&self, address: String, name: String, code: String) {
        let mut mem = self.0.mem.lock().unwrap();
        mem.ask = Some(BtAsk { address, name, kind: "show".into(), code });
        mem.reply = None;
        drop(mem);
        self.0.again.notify_one();
    }

    /// is this a pairing the person has just asked for?
    fn wanted(&self, address: &str) -> bool {
        self.0.mem.lock().unwrap().busy.contains(address)
    }
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    fn release(&self) {}

    async fn request_pin_code(&self, device: ObjectPath<'_>) -> Result<String, Refused> {
        let (address, name, _) = self.who(&device).await;
        self.ask(address, name, "pin", String::new()).await
    }

    async fn request_passkey(&self, device: ObjectPath<'_>) -> Result<u32, Refused> {
        let (address, name, _) = self.who(&device).await;
        self.ask(address, name, "passkey", String::new()).await?.trim().parse().map_err(|_| refused())
    }

    async fn display_pin_code(&self, device: ObjectPath<'_>, pincode: String) {
        let (address, name, _) = self.who(&device).await;
        self.show(address, name, pincode);
    }

    async fn display_passkey(&self, device: ObjectPath<'_>, passkey: u32, _entered: u16) {
        let (address, name, _) = self.who(&device).await;
        self.show(address, name, format!("{passkey:06}"));
    }

    async fn request_confirmation(&self, device: ObjectPath<'_>, passkey: u32) -> Result<(), Refused> {
        let (address, name, _) = self.who(&device).await;
        self.ask(address, name, "confirm", format!("{passkey:06}")).await.map(|_| ())
    }

    async fn request_authorization(&self, device: ObjectPath<'_>) -> Result<(), Refused> {
        let (address, name, _) = self.who(&device).await;
        if self.wanted(&address) {
            return Ok(());
        }
        self.ask(address, name, "confirm", String::new()).await.map(|_| ())
    }

    async fn authorize_service(&self, device: ObjectPath<'_>, _uuid: String) -> Result<(), Refused> {
        let (address, name, paired) = self.who(&device).await;
        if paired || self.wanted(&address) {
            return Ok(());
        }
        self.ask(address, name, "confirm", String::new()).await.map(|_| ())
    }

    fn cancel(&self) {
        let mut mem = self.0.mem.lock().unwrap();
        (mem.ask, mem.reply) = (None, None);
        drop(mem);
        self.0.again.notify_one();
    }
}

/// The menu is closed and a device waits: say so. A yes-or-no question gets its two buttons, and the answer is which
/// one was pressed; a code can only be typed in the menu.
async fn notify(kind: &str, name: &str, code: &str) -> Option<bool> {
    const WHO: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";
    let bus = zbus::Connection::session().await.ok()?;
    let notes = zbus::Proxy::new(&bus, WHO, PATH, WHO).await.ok()?;
    // listen before asking; the proxy takes the signal from the notification server only
    let mut pressed = notes.receive_signal("ActionInvoked").await.ok()?;
    let t = kvarts_config::i18n::catalog(&kvarts_config::i18n::ui_lang(None));
    let (body, buttons) = words(&t, kind, name, code);
    let actions: Vec<&str> = buttons.iter().flat_map(|(key, label)| [*key, label.as_str()]).collect();
    let hints: HashMap<&str, Value> = HashMap::from([("urgency", Value::U8(1))]);
    let summary = t.tr("Bluetooth pairing");
    let args = ("Kvarts", 0u32, "network-bluetooth", &*summary, &*body, &actions, &hints, 30_000i32);
    let id: u32 = match notes.call("Notify", &args).await {
        Ok(id) => id,
        Err(e) => {
            crate::log(format!("bluetooth: notify: {e}"));
            return None;
        }
    };
    while let Some(m) = pressed.next().await {
        match m.body().deserialize::<(u32, String)>() {
            Ok((of, key)) if of == id && key == "pair" => return Some(true),
            Ok((of, key)) if of == id && key == "cancel" => return Some(false),
            _ => {}
        }
    }
    None
}

/// the text of the notification and its buttons (key, label)
fn words(t: &kvarts_config::i18n::Catalog, kind: &str, name: &str, code: &str) -> (String, Vec<(&'static str, String)>) {
    let fill = |text: String| kvarts_config::i18n::fill(&text, &[("name", &name), ("code", &code)]);
    if kind != "confirm" {
        return (fill(t.tr("{name}: answer in the Bluetooth menu on the panel.")), Vec::new());
    }
    let body = if code.is_empty() { fill(t.tr("Pair with {name}?")) } else { fill(t.tr("Does {name} show the code {code}?")) };
    (body, vec![("pair", t.tr("Pair").to_string()), ("cancel", t.tr("Cancel").to_string())])
}

/// Tell BlueZ who answers for this desktop; again whenever BlueZ was restarted.
async fn keep_agent(bt: Arc<Bt>) {
    let path = ObjectPath::from_static_str_unchecked(AGENT_PATH);
    let mut registered = String::new();
    loop {
        let r = bt.bus.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(BLUEZ,)).await;
        let owner: String = r.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or_default();
        if !owner.is_empty() && owner != registered {
            let manager = (Some("org.bluez.AgentManager1"), "/org/bluez");
            let r = bt.bus.call_method(Some(BLUEZ), manager.1, manager.0, "RegisterAgent", &(&path, "KeyboardDisplay")).await;
            match r {
                Ok(_) => {
                    let _ = bt.bus.call_method(Some(BLUEZ), manager.1, manager.0, "RequestDefaultAgent", &(&path,)).await;
                    registered = owner;
                }
                Err(e) => crate::log(format!("bluetooth: agent: {e}")),
            }
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

/// serve bt.sock until the program ends
pub async fn run() -> Result<()> {
    let bus = zbus::Connection::system().await?;
    let (events, _) = broadcast::channel(16);
    let bt = Arc::new(Bt { bus, state: Default::default(), mem: Default::default(), events: events.clone(), again: Notify::new() });
    let initial = bt.read().await;
    *bt.state.lock().unwrap() = initial;
    bt.bus.object_server().at(AGENT_PATH, Agent(bt.clone())).await?;
    tokio::spawn(keep_agent(bt.clone()));
    tokio::spawn(bt.clone().poll());
    let (tx, mut rx) = mpsc::unbounded_channel::<BtCommand>();
    let b = bt.clone();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            // each on its own: a pairing waits for an `Answer` that comes after it
            let b = b.clone();
            tokio::spawn(async move { b.handle(cmd).await });
        }
    });
    let b = bt.clone();
    let snapshot: kvarts_ipc::Snapshot<BtEvent> = Arc::new(move || {
        // somebody new is listening: the state may be old
        if !kvarts_ipc::alive::probing() {
            b.again.notify_one();
        }
        BtEvent::Snapshot { state: b.state.lock().unwrap().clone() }
    });
    let on_cmd: kvarts_ipc::OnCommand<BtCommand> = Arc::new(move |c| {
        let _ = tx.send(c);
    });
    // names of devices and pairing codes: only for packages that declared "bluetooth"
    let guard = kvarts_ipc::Guard { command: |_| Some("bluetooth"), event: |e: BtEvent, may: &dyn Fn(&str) -> bool| may("bluetooth").then_some(e) };
    kvarts_ipc::serve_guarded("bt", events, snapshot, on_cmd, guard).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(address: &str, name: Option<&str>, paired: bool, connected: bool) -> (OwnedObjectPath, HashMap<String, Props>) {
        let owned = |v: Value| v.try_to_owned().unwrap();
        let mut p = Props::from([("Address".to_string(), owned(address.into())), ("Paired".to_string(), owned(paired.into())), ("Connected".to_string(), owned(connected.into()))]);
        if let Some(n) = name {
            p.insert("Name".into(), owned(n.into()));
            p.insert("Alias".into(), owned(n.into()));
        }
        let path = ObjectPath::try_from(format!("/org/bluez/hci0/dev_{}", address.replace(':', "_"))).unwrap();
        (path.into(), HashMap::from([(DEVICE.to_string(), p)]))
    }

    #[test]
    fn only_a_yes_or_no_question_gets_buttons() {
        let t = kvarts_config::i18n::catalog("en");
        let (body, buttons) = words(&t, "confirm", "Phones", "012345");
        assert_eq!((body.as_str(), buttons.iter().map(|b| b.0).collect::<Vec<_>>()), ("Does Phones show the code 012345?", vec!["pair", "cancel"]));
        assert_eq!(words(&t, "confirm", "Phones", "").0, "Pair with Phones?");
        for kind in ["pin", "passkey"] {
            assert!(words(&t, kind, "Keys", "").1.is_empty());
        }
    }

    #[test]
    fn connected_then_paired_then_named_strangers() {
        let objects = Objects::from([
            device("00:00:00:00:00:01", Some("Zeta"), false, false),
            device("00:00:00:00:00:02", None, false, false),
            device("00:00:00:00:00:03", Some("mouse"), true, false),
            device("00:00:00:00:00:04", Some("Phones"), true, true),
            device("00:00:00:00:00:05", Some("alpha"), false, false),
        ]);
        let names: Vec<String> = devices(&objects, &HashSet::new()).into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["Phones", "mouse", "alpha", "Zeta"]);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn owned(v: Value) -> OwnedValue {
        v.try_to_owned().unwrap()
    }
    fn dev(address: &str, alias: Option<&str>, name: Option<&str>, paired: bool, connected: bool) -> (OwnedObjectPath, HashMap<String, Props>) {
        let mut p = Props::from([("Address".to_string(), owned(address.into())), ("Paired".to_string(), owned(paired.into())), ("Connected".to_string(), owned(connected.into()))]);
        if let Some(n) = name {
            p.insert("Name".into(), owned(n.into()));
        }
        if let Some(a) = alias {
            p.insert("Alias".into(), owned(a.into()));
        }
        let path = ObjectPath::try_from(format!("/org/bluez/hci0/dev_{}", address.replace(':', "_"))).unwrap();
        (path.into(), HashMap::from([(DEVICE.to_string(), p)]))
    }
    fn adapter_obj(path: &str) -> (OwnedObjectPath, HashMap<String, Props>) {
        let p = Props::from([("Powered".to_string(), owned(true.into()))]);
        (ObjectPath::try_from(path.to_string()).unwrap().into(), HashMap::from([(ADAPTER.to_string(), p)]))
    }
    fn names(o: &Objects, busy: &HashSet<String>) -> Vec<String> {
        devices(o, busy).into_iter().map(|d| d.name).collect()
    }

    #[test]
    fn empty_objects_give_nothing() {
        assert!(devices(&Objects::new(), &HashSet::new()).is_empty());
        assert!(adapter(&Objects::new()).is_none());
    }

    #[test]
    fn a_nameless_stranger_is_hidden_but_a_nameless_paired_device_shows_its_address() {
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", None, None, false, false), dev("AA:AA:AA:AA:AA:02", None, None, true, false)]);
        let d = devices(&o, &HashSet::new());
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name, "AA:AA:AA:AA:AA:02");
    }

    #[test]
    fn a_connected_nameless_device_is_kept() {
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", None, None, false, true)]);
        assert_eq!(devices(&o, &HashSet::new()).len(), 1);
    }

    #[test]
    fn alias_beats_name() {
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", Some("My Buds"), Some("Buds Pro"), true, false)]);
        assert_eq!(names(&o, &HashSet::new()), ["My Buds"]);
    }

    #[test]
    fn name_without_alias_falls_back_to_the_address() {
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", None, Some("Buds"), false, false)]);
        assert_eq!(names(&o, &HashSet::new()), ["AA:AA:AA:AA:AA:01"]);
    }

    #[test]
    fn sorting_ignores_case_and_breaks_ties_by_address() {
        let o = Objects::from([
            dev("00:00:00:00:00:09", Some("same"), Some("same"), true, false),
            dev("00:00:00:00:00:02", Some("Same"), Some("Same"), true, false),
            dev("00:00:00:00:00:05", Some("beta"), Some("beta"), true, false),
        ]);
        let d = devices(&o, &HashSet::new());
        let order: Vec<&str> = d.iter().map(|d| d.address.as_str()).collect();
        assert_eq!(order, ["00:00:00:00:00:05", "00:00:00:00:00:02", "00:00:00:00:00:09"]);
    }

    #[test]
    fn busy_marks_only_the_listed_addresses() {
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", Some("a"), Some("a"), true, false), dev("AA:AA:AA:AA:AA:02", Some("b"), Some("b"), true, false)]);
        let busy: HashSet<String> = ["AA:AA:AA:AA:AA:02".to_string()].into();
        let d = devices(&o, &busy);
        assert!(!d[0].busy && d[1].busy);
    }

    #[test]
    fn battery_and_icon_come_from_their_interfaces() {
        let (path, mut ifaces) = dev("AA:AA:AA:AA:AA:01", Some("a"), Some("a"), true, true);
        ifaces.get_mut(DEVICE).unwrap().insert("Icon".into(), owned("audio-headset".into()));
        ifaces.insert(BATTERY.into(), Props::from([("Percentage".to_string(), owned(77u8.into()))]));
        let o = Objects::from([(path, ifaces)]);
        let d = &devices(&o, &HashSet::new())[0];
        assert_eq!((d.icon.as_str(), d.battery), ("audio-headset", Some(77)));
        let o = Objects::from([dev("AA:AA:AA:AA:AA:01", Some("a"), Some("a"), true, true)]);
        assert_eq!(devices(&o, &HashSet::new())[0].battery, None);
    }

    #[test]
    fn objects_that_are_not_devices_are_ignored() {
        let o = Objects::from([adapter_obj("/org/bluez/hci0"), dev("AA:AA:AA:AA:AA:01", Some("a"), Some("a"), true, false)]);
        assert_eq!(devices(&o, &HashSet::new()).len(), 1);
    }

    #[test]
    fn the_first_adapter_by_path_is_chosen() {
        let o = Objects::from([adapter_obj("/org/bluez/hci1"), adapter_obj("/org/bluez/hci0")]);
        assert_eq!(adapter(&o).unwrap().0, "/org/bluez/hci0");
    }

    #[test]
    fn prop_helpers_default_when_missing_or_mistyped() {
        let p = Props::from([("S".to_string(), owned("x".into())), ("B".to_string(), owned(true.into()))]);
        assert_eq!(text(&p, "S"), "x");
        assert_eq!(text(&p, "Missing"), "");
        assert_eq!(text(&p, "B"), "", "a boolean is not text");
        assert!(flag(&p, "B"));
        assert!(!flag(&p, "S"));
        assert!(!flag(&p, "Missing"));
        assert_eq!(get::<u8>(&p, "S"), None);
    }
}
