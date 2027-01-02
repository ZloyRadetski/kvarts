//! The network for the panel's applet (nm.sock): what NetworkManager knows, and the few things the applet asks of it.
//! It reads by polling: often while the menu is open (`Watch`), seldom otherwise, and not at all with nobody listening.
use anyhow::{Context, Result};
use futures_util::future::join_all;
use kvarts_proto::{NmCommand, NmEvent, NmLink, NmNetwork, NmSaved, NmShare, NmState};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, mpsc, Notify};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
const HOTSPOT_ID: &str = "Kvarts hotspot";

type Props = HashMap<String, OwnedValue>;
type Settings = HashMap<String, Props>;

fn get<T: TryFrom<OwnedValue>>(p: &Props, key: &str) -> Option<T> {
    p.get(key).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok())
}

fn text(p: &Props, key: &str) -> String {
    get::<String>(p, key).unwrap_or_default()
}

fn paths(p: &Props, key: &str) -> Vec<String> {
    get::<Vec<OwnedObjectPath>>(p, key).unwrap_or_default().into_iter().map(|p| p.to_string()).collect()
}

async fn all(bus: &zbus::Connection, path: &str, iface: &str) -> Props {
    let r = bus.call_method(Some(NM), path, Some("org.freedesktop.DBus.Properties"), "GetAll", &(iface,)).await;
    r.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or_default()
}

/// "WPA2", "WPA3", …; "" = open
fn security(flags: u32, wpa: u32, rsn: u32) -> &'static str {
    const PSK: u32 = 0x100;
    const EAP: u32 = 0x200;
    const SAE: u32 = 0x400;
    if (wpa | rsn) & EAP != 0 {
        "802.1X"
    } else if rsn & SAE != 0 && rsn & PSK == 0 {
        "WPA3"
    } else if rsn != 0 {
        "WPA2"
    } else if wpa != 0 {
        "WPA"
    } else if flags & 1 != 0 {
        "WEP"
    } else {
        ""
    }
}

fn band(mhz: u32) -> &'static str {
    match mhz {
        0 => "",
        1..=2999 => "2.4 GHz",
        3000..=5924 => "5 GHz",
        _ => "6 GHz",
    }
}

/// the fields of a `WIFI:` code are escaped with a backslash
fn qr_field(s: &str) -> String {
    let special = ['\\', ';', ',', ':', '"'];
    s.chars().flat_map(|c| if special.contains(&c) { vec!['\\', c] } else { vec![c] }).collect()
}

fn share(ssid: &str, password: &str) -> NmShare {
    let kind = if password.is_empty() { "nopass" } else { "WPA" };
    let code = format!("WIFI:T:{kind};S:{};P:{};;", qr_field(ssid), qr_field(password));
    let qr = qrcode::QrCode::new(code.as_bytes())
        .map(|c| c.to_colors().chunks(c.width()).map(|row| row.iter().map(|m| if *m == qrcode::Color::Dark { '1' } else { '0' }).collect()).collect())
        .unwrap_or_default();
    NmShare { ssid: ssid.into(), password: password.into(), qr }
}

const SHARE_LIFETIME: Duration = Duration::from_secs(120);

/// overwrite a shared secret before it is dropped
fn wipe(s: &mut NmShare) {
    // zero bytes are valid UTF-8
    unsafe { s.password.as_mut_vec() }.fill(0);
    std::hint::black_box(&s.password);
    s.password.clear();
    s.qr.iter_mut().for_each(|r| unsafe { r.as_mut_vec() }.fill(0));
    s.qr.clear();
}

fn drop_share(slot: &mut Option<NmShare>) {
    if let Some(mut s) = slot.take() {
        wipe(&mut s);
    }
}

const PASSWORD_ABC: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const PASSWORD_LEN: usize = 16;

/// letters and digits that are not mistaken for each other; a byte that would favour the first letters is skipped
fn password_from(mut next: impl FnMut() -> Result<u8>) -> Result<String> {
    let limit = 256 - 256 % PASSWORD_ABC.len();
    let mut out = String::with_capacity(PASSWORD_LEN);
    while out.len() < PASSWORD_LEN {
        let b = next()? as usize;
        if b < limit {
            out.push(PASSWORD_ABC[b % PASSWORD_ABC.len()] as char);
        }
    }
    Ok(out)
}

fn random_password() -> Result<String> {
    use std::io::Read;
    let mut f = std::io::BufReader::new(std::fs::File::open("/dev/urandom")?);
    password_from(|| {
        let mut b = [0u8; 1];
        f.read_exact(&mut b)?;
        Ok(b[0])
    })
}

#[derive(Clone)]
struct Device {
    path: String,
    name: String,
    wifi: bool,
    props: Props2,
}
type Props2 = Arc<Props>;

struct Saved {
    path: String,
    id: String,
    ssid: String,
    hotspot: bool,
    security: String,
    autoconnect: bool,
    /// "wifi", "wired" or "vpn"
    kind: &'static str,
}

/// a connection asked for, watched until it is up or gone
struct Pending {
    ssid: String,
    active: String,
    /// made for this attempt: removed if it fails, or the wrong password would be remembered
    created: Option<String>,
    /// older saved connection for the same SSID: removed only once the new one succeeds
    replace: Option<String>,
    since: Instant,
    secret: bool,
}

/// `new` is tried instead of `old`: the connection made for `old` that has to be deleted, if any
fn supersede(old: Pending, new: &mut Pending, uses: Option<&str>) -> Option<String> {
    let made = old.created?;
    if uses == Some(made.as_str()) {
        // the same connection is tried again: it is still on trial
        new.created = Some(made);
        new.replace = old.replace;
        return None;
    }
    if new.replace.as_ref() == Some(&made) {
        new.replace = old.replace;
    }
    Some(made)
}

#[derive(Default)]
struct Mem {
    watched: Option<Instant>,
    scanned: Option<Instant>,
    scan_until: Option<Instant>,
    /// device -> (when, rx, tx)
    traffic: HashMap<String, (Instant, u64, u64)>,
    pending: Option<Pending>,
    error: String,
    error_ssid: String,
    error_detail: String,
    share: Option<NmShare>,
    shared_at: Option<Instant>,
    airplane: bool,
    /// Bluetooth adapters airplane mode switched off
    bluetooth: Vec<String>,
}

pub struct Net {
    bus: zbus::Connection,
    state: Mutex<NmState>,
    mem: Mutex<Mem>,
    events: broadcast::Sender<NmEvent>,
    again: Notify,
}

impl Net {
    async fn devices(&self, manager: &Props) -> Vec<Device> {
        let list = paths(manager, "Devices");
        let props = join_all(list.iter().map(|p| all(&self.bus, p, "org.freedesktop.NetworkManager.Device"))).await;
        list.into_iter()
            .zip(props)
            .filter_map(|(path, p)| {
                let kind: u32 = get(&p, "DeviceType")?;
                (kind == 1 || kind == 2).then(|| Device { path, name: text(&p, "Interface"), wifi: kind == 2, props: Arc::new(p) })
            })
            .collect()
    }

    async fn saved(&self) -> Vec<Saved> {
        let r = self.bus.call_method(Some(NM), SETTINGS_PATH, Some("org.freedesktop.NetworkManager.Settings"), "ListConnections", &()).await;
        let list: Vec<OwnedObjectPath> = r.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or_default();
        let settings = join_all(list.iter().map(|p| async move {
            let r = self.bus.call_method(Some(NM), p, Some("org.freedesktop.NetworkManager.Settings.Connection"), "GetSettings", &()).await;
            r.ok().and_then(|m| m.body().deserialize::<Settings>().ok())
        }))
        .await;
        list.into_iter()
            .zip(settings)
            .filter_map(|(path, s)| {
                let s = s?;
                let c = s.get("connection")?;
                let id = text(c, "id");
                let kind = match text(c, "type").as_str() {
                    "802-3-ethernet" => "wired",
                    "802-11-wireless" => "wifi",
                    "vpn" | "wireguard" => "vpn",
                    _ => return None,
                };
                let (mut ssid, mut hotspot, mut sec) = (String::new(), false, String::new());
                let autoconnect = get::<bool>(c, "autoconnect").unwrap_or(true);
                if kind == "wifi" {
                    let wifi = s.get("802-11-wireless")?;
                    ssid = String::from_utf8_lossy(&get::<Vec<u8>>(wifi, "ssid")?).into_owned();
                    hotspot = text(wifi, "mode") == "ap";
                    if let Some(ws) = s.get("802-11-wireless-security") {
                        sec = match text(ws, "key-mgmt").as_str() {
                            "sae" => "WPA3".into(),
                            "wpa-psk" => "WPA2".into(),
                            "wpa-eap" | "wpa-eap-suite-b-192" => "802.1X".into(),
                            "none" => "WEP".into(),
                            other => other.to_string(),
                        };
                    }
                }
                Some(Saved { path: path.to_string(), id, ssid, hotspot, security: sec, autoconnect, kind })
            })
            .collect()
    }

    /// bytes per second of a device since the last reading
    fn traffic(&self, device: &str) -> (u64, u64) {
        let read = |f: &str| std::fs::read_to_string(format!("/sys/class/net/{device}/statistics/{f}")).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
        let (now, rx, tx) = (Instant::now(), read("rx_bytes"), read("tx_bytes"));
        let mut mem = self.mem.lock().unwrap();
        let before = mem.traffic.insert(device.to_string(), (now, rx, tx));
        match before {
            Some((t, r, x)) => {
                let s = now.duration_since(t).as_secs_f64().max(0.2);
                ((rx.saturating_sub(r) as f64 / s) as u64, (tx.saturating_sub(x) as f64 / s) as u64)
            }
            None => (0, 0),
        }
    }

    async fn ip4(&self, path: &str) -> (String, String, String) {
        if path.len() < 2 {
            return Default::default();
        }
        let p = all(&self.bus, path, "org.freedesktop.NetworkManager.IP4Config").await;
        let list = |key: &str| {
            get::<Vec<HashMap<String, OwnedValue>>>(&p, key).unwrap_or_default().iter().map(|a| text(a, "address")).filter(|a| !a.is_empty()).collect::<Vec<_>>()
        };
        (list("AddressData").first().cloned().unwrap_or_default(), text(&p, "Gateway"), list("NameserverData").join(", "))
    }

    async fn read(&self) -> NmState {
        let manager = all(&self.bus, NM_PATH, NM).await;
        if manager.is_empty() {
            return NmState::default();
        }
        let devices = self.devices(&manager).await;
        let saved = self.saved().await;
        let wifi_enabled = get(&manager, "WirelessEnabled").unwrap_or(false);
        let mut state = NmState { available: true, wifi: devices.iter().any(|d| d.wifi), wifi_enabled, ..Default::default() };
        let several = devices.iter().filter(|d| d.wifi).count() > 1;

        // the access points of each card, the strongest of each name
        let mut aps: HashMap<String, (NmNetwork, String)> = HashMap::new();
        for d in devices.iter().filter(|d| d.wifi) {
            let w = all(&self.bus, &d.path, "org.freedesktop.NetworkManager.Device.Wireless").await;
            let list = paths(&w, "AccessPoints");
            for (path, p) in list.iter().zip(join_all(list.iter().map(|p| all(&self.bus, p, "org.freedesktop.NetworkManager.AccessPoint"))).await) {
                let ssid = String::from_utf8_lossy(&get::<Vec<u8>>(&p, "Ssid").unwrap_or_default()).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let n = NmNetwork {
                    key: format!("{}/{ssid}", d.name),
                    signal: get::<u8>(&p, "Strength").unwrap_or(0),
                    security: security(get(&p, "Flags").unwrap_or(0), get(&p, "WpaFlags").unwrap_or(0), get(&p, "RsnFlags").unwrap_or(0)).into(),
                    saved: saved.iter().any(|s| s.ssid == ssid && !s.hotspot),
                    kind: "wifi".into(),
                    band: band(get(&p, "Frequency").unwrap_or(0)).into(),
                    device: if several { d.name.clone() } else { String::new() },
                    ssid,
                };
                if aps.get(&n.key).is_none_or(|(old, _)| old.signal < n.signal) {
                    aps.insert(n.key.clone(), (n, path.clone()));
                }
            }
        }

        // what is up
        let mut busy: Vec<String> = vec![];
        let mut up: Vec<String> = vec![];
        for path in paths(&manager, "ActiveConnections") {
            let a = all(&self.bus, &path, "org.freedesktop.NetworkManager.Connection.Active").await;
            let kind = match text(&a, "Type").as_str() {
                "802-3-ethernet" => "wired",
                "802-11-wireless" => "wifi",
                "vpn" | "wireguard" => "vpn",
                _ => continue, // loopback, bridges, tunnels of other programs
            };
            let device = paths(&a, "Devices").first().and_then(|p| devices.iter().find(|d| &d.path == p)).cloned();
            let mut l = NmLink { id: path.clone(), name: text(&a, "Id"), kind: kind.into(), connecting: get::<u32>(&a, "State") != Some(2), ..Default::default() };
            let conn = get::<OwnedObjectPath>(&a, "Connection").map(|p| p.to_string()).unwrap_or_default();
            up.push(conn.clone());
            l.hotspot = saved.iter().any(|s| s.path == conn && s.hotspot);
            let config = get::<OwnedObjectPath>(&a, "Ip4Config").map(|p| p.to_string()).unwrap_or_default();
            (l.ip, l.gateway, l.dns) = self.ip4(&config).await;
            if let Some(d) = device {
                l.device = d.name.clone();
                l.mac = text(&d.props, "HwAddress");
                (l.rx, l.tx) = self.traffic(&d.name);
                if d.wifi {
                    let w = all(&self.bus, &d.path, "org.freedesktop.NetworkManager.Device.Wireless").await;
                    let ssid = saved.iter().find(|s| s.path == conn).map(|s| s.ssid.clone()).unwrap_or_else(|| l.name.clone());
                    l.speed = get::<u32>(&w, "Bitrate").unwrap_or(0) / 1000;
                    if let Some((n, _)) = aps.get(&format!("{}/{ssid}", d.name)) {
                        (l.signal, l.security) = (n.signal, n.security.clone());
                    }
                    l.name = ssid.clone();
                    busy.push(format!("{}/{ssid}", d.name));
                } else {
                    let w = all(&self.bus, &d.path, "org.freedesktop.NetworkManager.Device.Wired").await;
                    l.speed = get::<u32>(&w, "Speed").unwrap_or(0);
                }
            }
            state.links.push(l);
        }
        if wifi_enabled {
            state.networks = aps.into_values().map(|(n, _)| n).filter(|n| !busy.contains(&n.key)).collect();
            state.networks.sort_by(|a, b| b.signal.cmp(&a.signal).then_with(|| a.key.cmp(&b.key)));
        }
        // saved wired and VPN connections that are down stand first: without them "Disconnect" could not be undone here.
        // A wired one needs a card with a cable (state 30 and above)
        let cable = devices.iter().any(|d| !d.wifi && get::<u32>(&d.props, "State").is_some_and(|s| s >= 30));
        let down = saved
            .iter()
            .filter(|s| (s.kind == "vpn" || (s.kind == "wired" && cable)) && !up.contains(&s.path))
            .map(|s| NmNetwork { key: s.path.clone(), kind: s.kind.into(), ssid: s.id.clone(), saved: true, ..Default::default() });
        state.networks.splice(0..0, down.collect::<Vec<_>>());

        let mut saved_wifi: Vec<NmSaved> = saved
            .iter()
            .filter(|s| s.kind == "wifi" && !s.hotspot && !s.ssid.is_empty())
            .map(|s| NmSaved { path: s.path.clone(), ssid: s.ssid.clone(), security: s.security.clone(), autoconnect: s.autoconnect })
            .collect();
        saved_wifi.sort_by(|a, b| a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
        saved_wifi.dedup_by(|a, b| a.ssid == b.ssid);
        state.saved = saved_wifi;

        let (to_delete_failed, to_delete_replaced) = {
            let mut mem = self.mem.lock().unwrap();
            let mut replaced = None;
            let failed = match &mem.pending {
                Some(p) => match state.links.iter().find(|l| l.id == p.active) {
                    Some(l) if !l.connecting => {
                        replaced = mem.pending.take().and_then(|p| p.replace);
                        None
                    }
                    Some(_) if p.since.elapsed() < Duration::from_secs(45) => None,
                    // NetworkManager needs a moment to list a new connection
                    None if p.since.elapsed() < Duration::from_secs(2) => None,
                    _ => mem.pending.take(),
                },
                None => None,
            };
            if let Some(p) = &failed {
                mem.error = if p.secret { "password" } else { "failed" }.into();
                mem.error_ssid = p.ssid.clone();
                mem.error_detail.clear();
            }
            if mem.shared_at.is_some_and(|t| t.elapsed() > SHARE_LIFETIME) {
                drop_share(&mut mem.share);
            }
            mem.airplane &= !wifi_enabled;
            state.airplane = mem.airplane;
            state.scanning = wifi_enabled && mem.scan_until.is_some_and(|t| t > Instant::now());
            state.error = mem.error.clone();
            state.error_ssid = mem.error_ssid.clone();
            state.error_detail = mem.error_detail.clone();
            state.share = mem.share.clone();
            (failed.and_then(|p| p.created), replaced)
        };
        if let Some(path) = to_delete_failed {
            let _ = self.delete(&path).await;
        }
        if let Some(path) = to_delete_replaced {
            let _ = self.delete(&path).await;
        }
        state
    }

    async fn delete(&self, path: &str) -> Result<()> {
        self.bus.call_method(Some(NM), path, Some("org.freedesktop.NetworkManager.Settings.Connection"), "Delete", &()).await?;
        Ok(())
    }

    async fn set_manager(&self, property: &str, on: bool) -> Result<()> {
        self.bus.call_method(Some(NM), NM_PATH, Some("org.freedesktop.DBus.Properties"), "Set", &(NM, property, Value::from(on))).await?;
        Ok(())
    }

    /// Bluetooth adapters that are on (BlueZ); none without it
    async fn powered_adapters(&self) -> Vec<String> {
        type Objects = HashMap<OwnedObjectPath, Settings>;
        let r = self.bus.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await;
        let objects: Objects = r.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or_default();
        objects.into_iter().filter(|(_, i)| i.get("org.bluez.Adapter1").is_some_and(|p| get(p, "Powered") == Some(true))).map(|(p, _)| p.to_string()).collect()
    }

    async fn power_adapter(&self, path: &str, on: bool) {
        let r = self.bus.call_method(Some("org.bluez"), path, Some("org.freedesktop.DBus.Properties"), "Set", &("org.bluez.Adapter1", "Powered", Value::from(on))).await;
        if let Err(e) = r {
            crate::log(format!("bluetooth: {e}"));
        }
    }

    async fn airplane(&self, on: bool) -> Result<()> {
        if on {
            let adapters = self.powered_adapters().await;
            for a in &adapters {
                self.power_adapter(a, false).await;
            }
            self.set_manager("WirelessEnabled", false).await?;
            let mut mem = self.mem.lock().unwrap();
            (mem.airplane, mem.bluetooth) = (true, adapters);
        } else {
            self.set_manager("WirelessEnabled", true).await?;
            let adapters = {
                let mut mem = self.mem.lock().unwrap();
                mem.airplane = false;
                std::mem::take(&mut mem.bluetooth)
            };
            for a in &adapters {
                self.power_adapter(a, true).await;
            }
        }
        Ok(())
    }

    async fn activate(&self, connection: &str, device: &str, target: &str) -> Result<String> {
        let args = (ObjectPath::try_from(connection)?, ObjectPath::try_from(device)?, ObjectPath::try_from(target)?);
        let r = self.bus.call_method(Some(NM), NM_PATH, Some(NM), "ActivateConnection", &args).await?;
        Ok(r.body().deserialize::<OwnedObjectPath>()?.to_string())
    }

    /// make a connection from `settings` and bring it up: (the saved connection, the active one)
    async fn add_and_activate(&self, settings: HashMap<&str, HashMap<&str, Value<'_>>>, device: &str, target: &str) -> Result<(String, String)> {
        let args = (settings, ObjectPath::try_from(device)?, ObjectPath::try_from(target)?);
        let r = self.bus.call_method(Some(NM), NM_PATH, Some(NM), "AddAndActivateConnection", &args).await?;
        let (c, a): (OwnedObjectPath, OwnedObjectPath) = r.body().deserialize()?;
        Ok((c.to_string(), a.to_string()))
    }

    /// the card a request is about: the named one, else the first
    async fn card(&self, name: &str) -> Result<Device> {
        let manager = all(&self.bus, NM_PATH, NM).await;
        self.devices(&manager).await.into_iter().find(|d| d.wifi && (name.is_empty() || d.name == name)).context("no wireless card")
    }

    async fn connect(&self, ssid: &str, device: &str, password: Option<String>) -> Result<()> {
        let card = self.card(device).await?;
        let password = password.filter(|p| !p.is_empty());
        let saved = self.saved().await.into_iter().find(|s| s.ssid == ssid && !s.hotspot);
        let mut uses = None;
        let (created, replace, active, secret) = match (saved, &password) {
            (Some(s), None) => {
                let active = self.activate(&s.path, &card.path, "/").await?;
                uses = Some(s.path);
                (None, None, active, !s.security.is_empty())
            }
            (old, _) => {
                // the access point, so that NetworkManager fills in the kind of security
                let w = all(&self.bus, &card.path, "org.freedesktop.NetworkManager.Device.Wireless").await;
                let mut ap = None;
                let mut ap_sec = "";
                for path in paths(&w, "AccessPoints") {
                    let p = all(&self.bus, &path, "org.freedesktop.NetworkManager.AccessPoint").await;
                    if get::<Vec<u8>>(&p, "Ssid").is_some_and(|s| s == ssid.as_bytes()) {
                        ap_sec = security(get(&p, "Flags").unwrap_or(0), get(&p, "WpaFlags").unwrap_or(0), get(&p, "RsnFlags").unwrap_or(0));
                        ap = Some(path);
                        break;
                    }
                }
                let ap = ap.context("the network is gone")?;
                let mut settings: HashMap<&str, HashMap<&str, Value>> = HashMap::new();
                if let Some(pw) = &password {
                    let key_mgmt = if ap_sec == "WPA3" { "sae" } else { "wpa-psk" };
                    settings.insert("802-11-wireless-security", HashMap::from([("key-mgmt", Value::from(key_mgmt)), ("psk", Value::from(pw.as_str()))]));
                }
                let (c, a) = self.add_and_activate(settings, &card.path, &ap).await?;
                // keep the old saved connection until the new one actually succeeds
                (Some(c), old.map(|s| s.path), a, password.is_some())
            }
        };
        self.wait_for(Pending { ssid: ssid.into(), active, created, replace, since: Instant::now(), secret }, uses.as_deref()).await;
        Ok(())
    }

    /// Watch this attempt from now on. What an earlier one that did not get through had made goes away, or the wrong
    /// password would stay saved. `uses` = the saved connection the new attempt goes by.
    async fn wait_for(&self, mut new: Pending, uses: Option<&str>) {
        let up: Vec<String> = self.state.lock().unwrap().links.iter().filter(|l| !l.connecting).map(|l| l.id.clone()).collect();
        let left = {
            let mut mem = self.mem.lock().unwrap();
            let left = mem.pending.take().filter(|old| !up.contains(&old.active)).and_then(|old| supersede(old, &mut new, uses));
            mem.pending = Some(new);
            left
        };
        if let Some(path) = left {
            let _ = self.delete(&path).await;
        }
    }

    async fn connect_hidden(&self, ssid: &str, device: &str, security: &str, password: Option<String>) -> Result<()> {
        let ssid = ssid.trim();
        anyhow::ensure!(!ssid.is_empty(), "empty network name");
        let card = self.card(device).await?;
        let password = password.filter(|p| !p.is_empty());
        let old = self.saved().await.into_iter().find(|s| s.ssid == ssid && !s.hotspot);
        let mut settings: HashMap<&str, HashMap<&str, Value>> = HashMap::from([
            ("connection", HashMap::from([("id", Value::from(ssid)), ("type", Value::from("802-11-wireless")), ("autoconnect", Value::from(true))])),
            ("802-11-wireless", HashMap::from([("ssid", Value::from(ssid.as_bytes().to_vec())), ("mode", Value::from("infrastructure")), ("hidden", Value::from(true))])),
        ]);
        if let Some(pw) = &password {
            let key_mgmt = match security {
                "sae" | "WPA3" => "sae",
                _ => "wpa-psk",
            };
            settings.insert("802-11-wireless-security", HashMap::from([("key-mgmt", Value::from(key_mgmt)), ("psk", Value::from(pw.as_str()))]));
        }
        let (c, a) = self.add_and_activate(settings, &card.path, "/").await?;
        self.wait_for(Pending {
            ssid: ssid.into(),
            active: a,
            created: Some(c),
            replace: old.map(|s| s.path),
            since: Instant::now(),
            secret: password.is_some(),
        }, None).await;
        Ok(())
    }

    async fn hotspot(&self, on: bool) -> Result<()> {
        if !on {
            let state = self.state.lock().unwrap().clone();
            for l in state.links.iter().filter(|l| l.hotspot) {
                self.disconnect(&l.id).await?;
            }
            return Ok(());
        }
        let card = self.card("").await?;
        if let Some(s) = self.saved().await.into_iter().find(|s| s.hotspot && s.id == HOTSPOT_ID) {
            self.activate(&s.path, &card.path, "/").await?;
            return Ok(());
        }
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        let ssid: Vec<u8> = if host.trim().is_empty() { b"Kvarts".to_vec() } else { host.trim().bytes().take(32).collect() };
        let password = random_password()?;
        let settings: HashMap<&str, HashMap<&str, Value>> = HashMap::from([
            ("connection", HashMap::from([("id", Value::from(HOTSPOT_ID)), ("autoconnect", Value::from(false))])),
            ("802-11-wireless", HashMap::from([("ssid", Value::from(ssid)), ("mode", Value::from("ap"))])),
            ("802-11-wireless-security", HashMap::from([("key-mgmt", Value::from("wpa-psk")), ("psk", Value::from(password))])),
            ("ipv4", HashMap::from([("method", Value::from("shared"))])),
            ("ipv6", HashMap::from([("method", Value::from("ignore"))])),
        ]);
        self.add_and_activate(settings, &card.path, "/").await?;
        Ok(())
    }

    async fn disconnect(&self, id: &str) -> Result<()> {
        self.bus.call_method(Some(NM), NM_PATH, Some(NM), "DeactivateConnection", &(ObjectPath::try_from(id)?,)).await?;
        Ok(())
    }

    async fn password_of(&self, ssid: &str) -> Result<String> {
        let saved = self.saved().await;
        let s = saved.iter().find(|s| s.ssid == ssid).context("not a saved network")?;
        let r = self.bus.call_method(Some(NM), s.path.as_str(), Some("org.freedesktop.NetworkManager.Settings.Connection"), "GetSecrets", &("802-11-wireless-security",)).await;
        // an open network has no such section
        let Ok(m) = r else { return Ok(String::new()) };
        let secrets: Settings = m.body().deserialize()?;
        Ok(secrets.get("802-11-wireless-security").map(|p| text(p, "psk")).unwrap_or_default())
    }

    async fn set_autoconnect(&self, ssid: &str, on: bool) -> Result<()> {
        for s in self.saved().await.into_iter().filter(|s| s.ssid == ssid && !s.hotspot) {
            let r = self.bus.call_method(Some(NM), s.path.as_str(), Some("org.freedesktop.NetworkManager.Settings.Connection"), "GetSettings", &()).await?;
            let mut settings: Settings = r.body().deserialize()?;
            if let Some(conn) = settings.get_mut("connection") {
                conn.insert("autoconnect".into(), OwnedValue::from(on));
            }
            self.bus.call_method(Some(NM), s.path.as_str(), Some("org.freedesktop.NetworkManager.Settings.Connection"), "Update", &(&settings,)).await?;
        }
        Ok(())
    }

    async fn handle(&self, cmd: NmCommand) {
        let mut ssid_of = String::new();
        let done: Result<()> = match cmd {
            NmCommand::Watch => {
                let mut mem = self.mem.lock().unwrap();
                let fresh = mem.watched.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
                mem.watched = Some(Instant::now());
                drop(mem);
                if !fresh {
                    return;
                }
                Ok(())
            }
            NmCommand::Scan => {
                self.scan_now(true).await;
                Ok(())
            }
            NmCommand::Wifi { on } => {
                if !on {
                    let mut mem = self.mem.lock().unwrap();
                    mem.error.clear();
                    mem.error_ssid.clear();
                    mem.error_detail.clear();
                    mem.scan_until = None;
                }
                self.set_manager("WirelessEnabled", on).await
            }
            NmCommand::Airplane { on } => self.airplane(on).await,
            NmCommand::Hotspot { on } => self.hotspot(on).await,
            NmCommand::Connect { ssid, device, password } => {
                {
                    let mut mem = self.mem.lock().unwrap();
                    mem.error.clear();
                    mem.error_ssid.clear();
                    mem.error_detail.clear();
                }
                ssid_of = ssid.clone();
                self.connect(&ssid, &device, password).await
            }
            NmCommand::ConnectHidden { ssid, device, security, password } => {
                {
                    let mut mem = self.mem.lock().unwrap();
                    mem.error.clear();
                    mem.error_ssid.clear();
                    mem.error_detail.clear();
                }
                ssid_of = ssid.clone();
                self.connect_hidden(&ssid, &device, &security, password).await
            }
            NmCommand::Disconnect { id } => self.disconnect(&id).await,
            // NetworkManager picks the card for it
            NmCommand::Activate { id } => self.activate(&id, "/", "/").await.map(|_| ()),
            NmCommand::Forget { ssid } => {
                let mut r = Ok(());
                for s in self.saved().await.iter().filter(|s| s.ssid == ssid && !s.hotspot) {
                    r = self.delete(&s.path).await;
                }
                r
            }
            NmCommand::SetAutoconnect { ssid, on } => self.set_autoconnect(&ssid, on).await,
            NmCommand::Share { ssid } => {
                if ssid.is_empty() {
                    drop_share(&mut self.mem.lock().unwrap().share);
                    Ok(())
                } else {
                    self.password_of(&ssid).await.map(|pw| {
                        let mut mem = self.mem.lock().unwrap();
                        drop_share(&mut mem.share);
                        mem.share = Some(share(&ssid, &pw));
                        mem.shared_at = Some(Instant::now());
                    })
                }
            }
            NmCommand::ClearError => {
                let mut mem = self.mem.lock().unwrap();
                mem.error.clear();
                mem.error_ssid.clear();
                mem.error_detail.clear();
                Ok(())
            }
        };
        if let Err(e) = done {
            crate::log(format!("network: {e}"));
            let mut mem = self.mem.lock().unwrap();
            mem.error = "failed".into();
            mem.error_ssid = ssid_of;
            mem.error_detail = e.to_string().chars().take(160).collect();
        }
        self.again.notify_one();
    }

    /// ask the cards to look around (`force` bypasses the 10 s passive throttle)
    async fn scan_now(&self, force: bool) {
        {
            let mut mem = self.mem.lock().unwrap();
            if !force && mem.scanned.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
                return;
            }
            let now = Instant::now();
            mem.scanned = Some(now);
            mem.scan_until = Some(now + Duration::from_secs(4));
        }
        let manager = all(&self.bus, NM_PATH, NM).await;
        for d in self.devices(&manager).await.into_iter().filter(|d| d.wifi) {
            let options: HashMap<&str, Value> = HashMap::new();
            // refused while it is already scanning or switched off: nothing to do about it
            let _ = self.bus.call_method(Some(NM), d.path.as_str(), Some("org.freedesktop.NetworkManager.Device.Wireless"), "RequestScan", &(options,)).await;
        }
    }

    async fn poll(self: Arc<Self>) {
        loop {
            let watched = {
                let mem = self.mem.lock().unwrap();
                mem.watched.is_some_and(|t| t.elapsed() < Duration::from_secs(5))
                    || mem.pending.is_some()
                    || mem.scan_until.is_some_and(|t| t > Instant::now())
            };
            if self.events.receiver_count() > 0 {
                if watched {
                    self.scan_now(false).await;
                }
                let state = self.read().await;
                let changed = {
                    let mut old = self.state.lock().unwrap();
                    let changed = *old != state;
                    *old = state.clone();
                    changed
                };
                if changed {
                    let _ = self.events.send(NmEvent::Snapshot { state });
                }
            }
            let wait = Duration::from_millis(if watched { 1500 } else { 10000 });
            tokio::select! { _ = tokio::time::sleep(wait) => {} _ = self.again.notified() => {} }
        }
    }
}

/// serve nm.sock until the program ends
pub async fn run() -> Result<()> {
    let bus = zbus::Connection::system().await?;
    let (events, _) = broadcast::channel(16);
    let net = Arc::new(Net { bus, state: Default::default(), mem: Default::default(), events: events.clone(), again: Notify::new() });
    // prime the first snapshot so the very first client sees real state immediately
    let initial = net.read().await;
    *net.state.lock().unwrap() = initial;
    tokio::spawn(net.clone().poll());
    let (tx, mut rx) = mpsc::unbounded_channel::<NmCommand>();
    let n = net.clone();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let n = n.clone();
            tokio::spawn(async move { n.handle(cmd).await });
        }
    });
    let n = net.clone();
    let last_wake = Arc::new(Mutex::new(Option::<Instant>::None));
    let snapshot: kvarts_ipc::Snapshot<NmEvent> = Arc::new(move || {
        // rate-limit refresh triggers so short-lived snapshot clients (e.g. kvarts-taskmgr) do not storm NetworkManager
        if !kvarts_ipc::alive::probing() {
            let mut lw = last_wake.lock().unwrap();
            if lw.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
                *lw = Some(Instant::now());
                n.again.notify_one();
            }
        }
        NmEvent::Snapshot { state: n.state.lock().unwrap().clone() }
    });
    let on_cmd: kvarts_ipc::OnCommand<NmCommand> = Arc::new(move |c| {
        let _ = tx.send(c);
    });
    // names of networks, addresses and passwords: only for packages that declared "network"
    let guard = kvarts_ipc::Guard { command: |_| Some("network"), event: |e: NmEvent, may: &dyn Fn(&str) -> bool| may("network").then_some(e) };
    kvarts_ipc::serve_guarded("nm", events, snapshot, on_cmd, guard).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_that_is_replaced_leaves_nothing_behind() {
        let p = |created: Option<&str>, replace: Option<&str>| Pending {
            ssid: "x".into(), active: String::new(), created: created.map(Into::into), replace: replace.map(Into::into), since: Instant::now(), secret: true,
        };
        assert_eq!(supersede(p(Some("/1"), None), &mut p(Some("/2"), None), None).as_deref(), Some("/1"));
        assert_eq!(supersede(p(None, None), &mut p(Some("/2"), None), None), None);
        // the same one tried again stays, and is still on trial
        let mut new = p(None, None);
        assert_eq!(supersede(p(Some("/1"), Some("/0")), &mut new, Some("/1")), None);
        assert_eq!((new.created.as_deref(), new.replace.as_deref()), (Some("/1"), Some("/0")));
        // the working connection is replaced, not the trial that came between
        let mut new = p(Some("/2"), Some("/1"));
        assert_eq!(supersede(p(Some("/1"), Some("/0")), &mut new, None).as_deref(), Some("/1"));
        assert_eq!(new.replace.as_deref(), Some("/0"));
    }

    #[test]
    fn security_is_named_by_what_the_access_point_offers() {
        assert_eq!(security(0, 0, 0), "");
        assert_eq!(security(1, 0, 0), "WEP");
        assert_eq!(security(1, 0x100, 0), "WPA");
        assert_eq!(security(1, 0, 0x100), "WPA2");
        assert_eq!(security(1, 0, 0x400), "WPA3");
        assert_eq!(security(1, 0, 0x500), "WPA2"); // both: the older devices still join
        assert_eq!(security(1, 0, 0x200), "802.1X");
    }

    #[test]
    fn passwords_are_long_and_unbiased() {
        // a byte above the limit is skipped, not folded onto the first letters
        let mut bytes = vec![255u8, 254, 248].into_iter().chain(0..255u8).cycle();
        let p = password_from(|| Ok(bytes.next().unwrap())).unwrap();
        assert_eq!(p.len(), PASSWORD_LEN);
        assert!(p.bytes().all(|c| PASSWORD_ABC.contains(&c)));
        assert_eq!(&p[..2], "ab");
        assert!(random_password().unwrap().len() >= 16);
    }

    #[test]
    fn a_wiped_share_is_empty() {
        let mut s = Some(share("home", "secret12"));
        drop_share(&mut s);
        assert!(s.is_none());
    }

    #[test]
    fn a_qr_code_escapes_and_a_share_hides_its_password() {
        assert_eq!(qr_field(r#"a;b:c\"#), r#"a\;b\:c\\"#);
        let s = share("home", "secret12");
        assert!(s.qr.len() >= 21 && s.qr.iter().all(|r| r.len() == s.qr.len()));
        assert!(!format!("{s:?}").contains("secret12"));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn security_precedence() {
        // 802.1X wins over everything, in either word
        assert_eq!(security(1, 0x200, 0x100), "802.1X");
        assert_eq!(security(0, 0x600, 0), "802.1X");
        // SAE together with PSK is transition mode: WPA2
        assert_eq!(security(0, 0, 0x500), "WPA2");
        // an RSN word with no known flag is still WPA2
        assert_eq!(security(0, 0, 0x1), "WPA2");
        // WPA beats the WEP privacy bit
        assert_eq!(security(1, 0x1, 0), "WPA");
        // the privacy bit alone is WEP, and other flag bits are not
        assert_eq!(security(2, 0, 0), "");
    }

    #[test]
    fn band_edges() {
        assert_eq!(band(0), "");
        assert_eq!(band(1), "2.4 GHz");
        assert_eq!(band(2412), "2.4 GHz");
        assert_eq!(band(2999), "2.4 GHz");
        assert_eq!(band(3000), "5 GHz");
        assert_eq!(band(5180), "5 GHz");
        assert_eq!(band(5924), "5 GHz");
        assert_eq!(band(5925), "6 GHz");
        assert_eq!(band(7115), "6 GHz");
    }

    #[test]
    fn qr_field_escapes_each_special_once() {
        assert_eq!(qr_field(""), "");
        assert_eq!(qr_field("plain"), "plain");
        assert_eq!(qr_field("a,b"), "a\\,b");
        assert_eq!(qr_field("\"q\""), "\\\"q\\\"");
        assert_eq!(qr_field("ü ф"), "ü ф");
        assert_eq!(qr_field(r"\;"), r"\\\;");
    }

    #[test]
    fn share_fields_and_open_networks() {
        let s = share("home", "pw123456");
        assert_eq!((s.ssid.as_str(), s.password.as_str()), ("home", "pw123456"));
        let open = share("cafe", "");
        assert!(open.password.is_empty());
        assert!(!open.qr.is_empty());
        assert!(open.qr.iter().all(|r| r.chars().all(|c| c == '0' || c == '1')));
        // a different code gives a different picture
        assert_ne!(s.qr, open.qr);
    }

    #[test]
    fn share_qr_is_square_and_has_finder_corner() {
        let s = share("a", "b");
        let n = s.qr.len();
        assert!(n >= 21);
        assert!(s.qr.iter().all(|r| r.len() == n));
        // the top-left finder pattern starts with seven dark modules
        assert!(s.qr[0].starts_with("1111111"));
    }

    #[test]
    fn share_with_hostile_ssid_still_makes_a_code() {
        let s = share("a;b:\"c\\", "p;w");
        assert!(!s.qr.is_empty());
    }

    #[test]
    fn wipe_clears_everything() {
        let mut s = share("n", "secret99");
        wipe(&mut s);
        assert!(s.password.is_empty() && s.qr.is_empty());
        assert_eq!(s.ssid, "n", "the name is not secret");
    }

    #[test]
    fn drop_share_on_an_empty_slot_is_a_noop() {
        let mut slot: Option<NmShare> = None;
        drop_share(&mut slot);
        assert!(slot.is_none());
    }

    #[test]
    fn password_alphabet_has_no_lookalikes() {
        for c in b"01ilo" {
            assert!(!PASSWORD_ABC.contains(c), "{}", *c as char);
        }
        assert_eq!(PASSWORD_ABC.len(), 31);
    }

    #[test]
    fn password_from_skips_biased_bytes_and_maps_the_rest() {
        // 248 = 256 - 256 % 31 is the first rejected byte
        let mut it = [248u8, 255, 0, 1, 30, 31].into_iter().chain(std::iter::repeat(0));
        let p = password_from(|| Ok(it.next().unwrap())).unwrap();
        // bytes 0, 1, 30, 31 map to alphabet indexes 0, 1, 30, 0
        let abc = PASSWORD_ABC;
        let want: String = [0usize, 1, 30, 0].iter().map(|i| abc[*i] as char).collect();
        assert_eq!(&p[..4], want);
        assert_eq!(p.len(), PASSWORD_LEN);
    }

    #[test]
    fn password_from_propagates_a_read_error() {
        let mut n = 0;
        let r = password_from(|| {
            n += 1;
            if n > 3 { anyhow::bail!("no entropy") } else { Ok(0) }
        });
        assert!(r.is_err());
    }

    #[test]
    fn passwords_differ_between_calls() {
        assert_ne!(random_password().unwrap(), random_password().unwrap());
    }

    #[test]
    fn hotspot_and_share_constants() {
        assert_eq!(PASSWORD_LEN, 16);
        assert!(SHARE_LIFETIME.as_secs() > 0 && SHARE_LIFETIME.as_secs() <= 300);
        assert!(!HOTSPOT_ID.is_empty());
    }
}
