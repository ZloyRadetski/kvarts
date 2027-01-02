//! Live Network (nm.sock) and Bluetooth (bt.sock) client for Kvarts Settings.
//! Keeps persistent connections to kvarts-netd in background threads, pushes state snapshots
//! into the Slint UI (`NetUi` / `BtUi`), and sends commands immediately without blocking the UI.
use crate::{BtDevItem, BtUi, MainWindow, NetAvailItem, NetLinkItem, NetSavedItem, NetUi};
use kvarts_config::i18n::{fill, tr};
use kvarts_proto::{BtCommand, BtEvent, BtState, NmCommand, NmEvent, NmShare, NmState};
use slint::{ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel, Weak};
use std::{
    cell::{Cell, RefCell},
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

/// Render a QR matrix (`Vec<String>` of '1'/'0') into a crisp RGB Slint image with a 2-module quiet zone.
fn qr_image(share: &NmShare) -> Image {
    let n = share.qr.len();
    if n == 0 {
        return Image::default();
    }
    let pad = 2usize;
    let total = n + pad * 2;
    let scale = (200 / total).max(4);
    let side = (total * scale) as u32;
    let mut buf = SharedPixelBuffer::<Rgb8Pixel>::new(side, side);
    let pixels = buf.make_mut_slice();
    pixels.fill(Rgb8Pixel::new(255, 255, 255));
    for (y, row) in share.qr.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            if ch != b'1' {
                continue;
            }
            let x0 = (x + pad) * scale;
            let y0 = (y + pad) * scale;
            for dy in 0..scale {
                let off = (y0 + dy) * (side as usize) + x0;
                for dx in 0..scale {
                    pixels[off + dx] = Rgb8Pixel::new(15, 15, 17);
                }
            }
        }
    }
    Image::from_rgb8(buf)
}

/// what stands under "Details": the service's own words and where its log is
fn technical(detail: &str) -> String {
    let log = "journalctl --user -u kvarts-netd";
    if detail.is_empty() { log.to_string() } else { format!("{detail}\n{log}") }
}

fn format_rate(b: u64) -> String {
    if b < 1024 {
        fill(&tr("{n} B/s"), &[("n", &b.to_string())])
    } else if b < 1_048_576 {
        fill(&tr("{n} KiB/s"), &[("n", &format!("{:.1}", b as f64 / 1024.0))])
    } else {
        fill(&tr("{n} MiB/s"), &[("n", &format!("{:.1}", b as f64 / 1_048_576.0))])
    }
}

fn bt_kind_tag(icon: &str) -> &'static str {
    match icon {
        "audio-headset" | "audio-headphones" => "AUDIO",
        "audio-card" => "SPKR",
        "input-mouse" => "MOUSE",
        "input-keyboard" => "KEYB",
        "input-gaming" => "GAME",
        "phone" => "PHONE",
        "computer" => "PC",
        "camera-photo" | "camera-video" => "CAM",
        "printer" => "PRINT",
        _ => "BT",
    }
}

/// Spawn a reconnecting background thread for one kvarts-netd socket.
fn spawn_sock<C, E, F>(name: &'static str, cmd_rx: mpsc::Receiver<C>, active: Arc<AtomicBool>, on_msg: F)
where
    C: serde::Serialize + Send + 'static,
    E: serde::de::DeserializeOwned + Send + 'static,
    F: Fn(Option<E>) + Send + 'static,
{
    std::thread::spawn(move || {
        let path = kvarts_ipc::runtime_dir().join(format!("{name}.sock"));
        let mut was_connected = false;
        loop {
            // Drain any stale commands while disconnected if not active
            if !active.load(Ordering::Relaxed) {
                while cmd_rx.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            let Ok(stream) = UnixStream::connect(&path) else {
                if was_connected {
                    was_connected = false;
                    on_msg(None);
                }
                while cmd_rx.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_millis(1200));
                continue;
            };
            was_connected = true;
            let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
            let Ok(mut writer) = stream.try_clone() else {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            };
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                // Flush outgoing commands
                let mut write_err = false;
                while let Ok(cmd) = cmd_rx.try_recv() {
                    if let Ok(json) = serde_json::to_string(&cmd) {
                        if writeln!(writer, "{json}").is_err() || writer.flush().is_err() {
                            write_err = true;
                            break;
                        }
                    }
                }
                if write_err {
                    break;
                }
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break, // EOF: daemon restarted
                    Ok(_) => {
                        if let Ok(ev) = serde_json::from_str::<E>(&line) {
                            on_msg(Some(ev));
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                        // Normal poll tick; loop to check outgoing commands or deactivation
                    }
                    Err(_) => break,
                }
                if !active.load(Ordering::Relaxed) {
                    // Flush any final cleanup commands (like StopDiscovery / Share("")) before closing
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        if let Ok(json) = serde_json::to_string(&cmd) {
                            let _ = writeln!(writer, "{json}");
                        }
                    }
                    let _ = writer.flush();
                    break;
                }
            }
            if active.load(Ordering::Relaxed) {
                was_connected = false;
                on_msg(None);
                std::thread::sleep(Duration::from_millis(800));
            }
        }
    });
}

pub struct NetBridge {
    nm_tx: mpsc::Sender<NmCommand>,
    bt_tx: mpsc::Sender<BtCommand>,
    nm_active: Arc<AtomicBool>,
    bt_active: Arc<AtomicBool>,
    nm_state: RefCell<NmState>,
    bt_state: RefCell<BtState>,
    nm_ok: Cell<bool>,
    bt_ok: Cell<bool>,
    nm_filter: RefCell<String>,
    last_watch: Cell<Instant>,
    nm_rx: mpsc::Receiver<Option<NmState>>,
    bt_rx: mpsc::Receiver<Option<BtState>>,
    ui: Weak<MainWindow>,
}

impl NetBridge {
    pub fn start(ui: &MainWindow) -> Rc<Self> {
        let (nm_cmd_tx, nm_cmd_rx) = mpsc::channel::<NmCommand>();
        let (bt_cmd_tx, bt_cmd_rx) = mpsc::channel::<BtCommand>();
        let (nm_ev_tx, nm_ev_rx) = mpsc::channel::<Option<NmState>>();
        let (bt_ev_tx, bt_ev_rx) = mpsc::channel::<Option<BtState>>();
        let nm_active = Arc::new(AtomicBool::new(false));
        let bt_active = Arc::new(AtomicBool::new(false));

        spawn_sock::<NmCommand, NmEvent, _>("nm", nm_cmd_rx, nm_active.clone(), move |ev| {
            let msg = ev.map(|NmEvent::Snapshot { state }| state);
            let _ = nm_ev_tx.send(msg);
        });
        spawn_sock::<BtCommand, BtEvent, _>("bt", bt_cmd_rx, bt_active.clone(), move |ev| match ev {
            Some(BtEvent::Snapshot { state }) => {
                let _ = bt_ev_tx.send(Some(state));
            }
            Some(BtEvent::Done { .. }) => {}
            None => {
                let _ = bt_ev_tx.send(None);
            }
        });

        let bridge = Rc::new(Self {
            nm_tx: nm_cmd_tx,
            bt_tx: bt_cmd_tx,
            nm_active,
            bt_active,
            nm_state: RefCell::new(NmState::default()),
            bt_state: RefCell::new(BtState::default()),
            nm_ok: Cell::new(false),
            bt_ok: Cell::new(false),
            nm_filter: RefCell::new(String::new()),
            last_watch: Cell::new(Instant::now() - Duration::from_secs(10)),
            nm_rx: nm_ev_rx,
            bt_rx: bt_ev_rx,
            ui: ui.as_weak(),
        });

        bridge.bind_callbacks(ui);
        bridge
    }

    fn bind_callbacks(self: &Rc<Self>, ui: &MainWindow) {
        let nu = ui.global::<NetUi>();
        {
            let tx = self.nm_tx.clone();
            nu.on_set_wifi(move |on| {
                let _ = tx.send(NmCommand::Wifi { on });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_set_airplane(move |on| {
                let _ = tx.send(NmCommand::Airplane { on });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_set_hotspot(move |on| {
                let _ = tx.send(NmCommand::Hotspot { on });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_scan(move || {
                let _ = tx.send(NmCommand::Scan);
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_connect(move |ssid, device, password| {
                let pw = password.to_string();
                let _ = tx.send(NmCommand::Connect {
                    ssid: ssid.to_string(),
                    device: device.to_string(),
                    password: if pw.is_empty() { None } else { Some(pw) },
                });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_connect_hidden(move |ssid, security, password| {
                let pw = password.to_string();
                let _ = tx.send(NmCommand::ConnectHidden {
                    ssid: ssid.to_string(),
                    device: String::new(),
                    security: security.to_string(),
                    password: if pw.is_empty() { None } else { Some(pw) },
                });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_activate(move |id| {
                let _ = tx.send(NmCommand::Activate { id: id.to_string() });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_disconnect(move |id| {
                let _ = tx.send(NmCommand::Disconnect { id: id.to_string() });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_share(move |ssid| {
                let _ = tx.send(NmCommand::Share { ssid: ssid.to_string() });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_set_autoconnect(move |ssid, on| {
                let _ = tx.send(NmCommand::SetAutoconnect { ssid: ssid.to_string(), on });
            });
        }
        {
            let tx = self.nm_tx.clone();
            nu.on_clear_error(move || {
                let _ = tx.send(NmCommand::ClearError);
            });
        }
        {
            let this = Rc::downgrade(self);
            nu.on_set_filter(move |q| {
                if let Some(this) = this.upgrade() {
                    *this.nm_filter.borrow_mut() = q.to_string();
                    this.push_nm();
                }
            });
        }

        let bu = ui.global::<BtUi>();
        {
            let tx = self.bt_tx.clone();
            bu.on_set_power(move |on| {
                let _ = tx.send(BtCommand::Power { on });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_set_discoverable(move |on| {
                let _ = tx.send(BtCommand::Discoverable { on });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_set_scan(move |on| {
                let _ = tx.send(BtCommand::Scan { on });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_connect(move |address| {
                let _ = tx.send(BtCommand::Connect { address: address.to_string() });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_disconnect(move |address| {
                let _ = tx.send(BtCommand::Disconnect { address: address.to_string() });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_answer(move |ok, code| {
                let _ = tx.send(BtCommand::Answer { ok, code: code.to_string() });
            });
        }
        {
            let tx = self.bt_tx.clone();
            bu.on_clear_error(move || {
                let _ = tx.send(BtCommand::ClearError);
            });
        }
    }

    /// Forgetting asks first (the window does), so these are not bound to the views' buttons.
    pub fn forget_wifi(&self, ssid: &str) {
        let _ = self.nm_tx.send(NmCommand::Forget { ssid: ssid.to_string() });
    }

    pub fn forget_bt(&self, address: &str) {
        let _ = self.bt_tx.send(BtCommand::Forget { address: address.to_string() });
    }

    /// a device's name for the question; the address when it has none
    pub fn bt_name(&self, address: &str) -> String {
        self.bt_state.borrow().devices.iter().find(|d| d.address == address).map(|d| d.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| address.to_string())
    }

    /// Tell the bridge which page is currently shown.
    pub fn set_page(&self, page: &str, searching: bool) {
        let want_nm = page == "wifi" && !searching;
        let want_bt = page == "bluetooth" && !searching;
        let was_nm = self.nm_active.swap(want_nm, Ordering::Relaxed);
        let was_bt = self.bt_active.swap(want_bt, Ordering::Relaxed);

        if was_nm && !want_nm && self.nm_state.borrow().share.is_some() {
            let _ = self.nm_tx.send(NmCommand::Share { ssid: String::new() });
        }
        if was_bt && !want_bt && self.bt_state.borrow().scanning {
            let _ = self.bt_tx.send(BtCommand::Scan { on: false });
        }
        if want_nm && !was_nm {
            let _ = self.nm_tx.send(NmCommand::Watch);
            self.last_watch.set(Instant::now());
            self.push_nm();
        }
        if want_bt && !was_bt {
            let _ = self.bt_tx.send(BtCommand::Watch);
            self.last_watch.set(Instant::now());
            self.push_bt();
        }
    }

    /// Called on the Settings timer (~500 ms): drain snapshots and keep Watch alive.
    pub fn tick(&self) {
        let mut nm_dirty = false;
        while let Ok(ev) = self.nm_rx.try_recv() {
            match ev {
                Some(st) => {
                    self.nm_ok.set(true);
                    *self.nm_state.borrow_mut() = st;
                }
                None => {
                    self.nm_ok.set(false);
                }
            }
            nm_dirty = true;
        }
        if nm_dirty {
            self.push_nm();
        }

        let mut bt_dirty = false;
        while let Ok(ev) = self.bt_rx.try_recv() {
            match ev {
                Some(st) => {
                    self.bt_ok.set(true);
                    *self.bt_state.borrow_mut() = st;
                }
                None => {
                    self.bt_ok.set(false);
                }
            }
            bt_dirty = true;
        }
        if bt_dirty {
            self.push_bt();
        }

        if self.last_watch.get().elapsed() >= Duration::from_secs(2) {
            self.last_watch.set(Instant::now());
            if self.nm_active.load(Ordering::Relaxed) {
                let _ = self.nm_tx.send(NmCommand::Watch);
            }
            if self.bt_active.load(Ordering::Relaxed) {
                let _ = self.bt_tx.send(BtCommand::Watch);
            }
        }
    }

    /// Re-apply translated text when UI language changes.
    pub fn refresh_lang(&self) {
        if self.nm_active.load(Ordering::Relaxed) {
            self.push_nm();
        }
        if self.bt_active.load(Ordering::Relaxed) {
            self.push_bt();
        }
    }

    fn push_nm(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let st = self.nm_state.borrow();
        let nu = ui.global::<NetUi>();
        nu.set_daemon_ok(self.nm_ok.get());
        nu.set_available(st.available);
        nu.set_has_wifi(st.wifi);
        nu.set_wifi_enabled(st.wifi_enabled);
        nu.set_airplane(st.airplane);
        nu.set_scanning(st.scanning);
        nu.set_hotspot_on(st.links.iter().any(|l| l.hotspot));

        // what a person reads, and apart from it what an administrator does
        let mut details = String::new();
        let err_msg = if st.error == "password" {
            fill(&tr("Could not connect to {name}. Check the password."), &[("name", &st.error_ssid)])
        } else if !st.error.is_empty() {
            details = technical(&st.error_detail);
            if st.error_ssid.is_empty() {
                tr("That did not work. Try again.")
            } else {
                fill(&tr("Could not connect to {name}."), &[("name", &st.error_ssid)])
            }
        } else {
            String::new()
        };
        nu.set_error_details(ss(details));
        nu.set_error(ss(err_msg));
        nu.set_error_ssid(ss(&st.error_ssid));

        if let Some(sh) = &st.share {
            nu.set_has_share(true);
            nu.set_share_ssid(ss(&sh.ssid));
            nu.set_share_password(ss(&sh.password));
            nu.set_share_qr(qr_image(sh));
        } else {
            nu.set_has_share(false);
            nu.set_share_ssid(ss(""));
            nu.set_share_password(ss(""));
            nu.set_share_qr(Image::default());
        }

        let links: Vec<NetLinkItem> = st
            .links
            .iter()
            .map(|l| {
                let sub = if l.connecting {
                    tr("Connecting…")
                } else if l.hotspot {
                    tr("Hotspot active")
                } else {
                    let mut parts = vec![];
                    if !l.ip.is_empty() {
                        parts.push(l.ip.clone());
                    }
                    parts.push(format!("↓ {}  ↑ {}", format_rate(l.rx), format_rate(l.tx)));
                    parts.join(" · ")
                };
                NetLinkItem {
                    id: ss(&l.id),
                    name: ss(&l.name),
                    kind: ss(&l.kind),
                    device: ss(&l.device),
                    connecting: l.connecting,
                    hotspot: l.hotspot,
                    signal: if l.hotspot { 100 } else { l.signal as i32 },
                    security: ss(&l.security),
                    sub: ss(sub),
                    ip: ss(&l.ip),
                    gateway: ss(&l.gateway),
                    dns: ss(&l.dns),
                    mac: ss(&l.mac),
                    speed: ss(if l.speed > 0 { fill(&tr("{n} Mbit/s"), &[("n", &l.speed.to_string())]) } else { String::new() }),
                }
            })
            .collect();
        nu.set_links(ModelRc::from(Rc::new(VecModel::from(links))));

        let q = self.nm_filter.borrow().trim().to_lowercase();
        let networks: Vec<NetAvailItem> = st
            .networks
            .iter()
            .filter(|n| q.is_empty() || n.ssid.to_lowercase().contains(&q))
            .map(|n| NetAvailItem {
                key: ss(&n.key),
                kind: ss(&n.kind),
                ssid: ss(&n.ssid),
                device: ss(&n.device),
                signal: n.signal as i32,
                security: ss(&n.security),
                saved: n.saved,
                band: ss(&n.band),
            })
            .collect();
        nu.set_networks(ModelRc::from(Rc::new(VecModel::from(networks))));

        let saved: Vec<NetSavedItem> = st
            .saved
            .iter()
            .map(|s| NetSavedItem {
                ssid: ss(&s.ssid),
                security: ss(if s.security.is_empty() { tr("Open") } else { s.security.clone() }),
                autoconnect: s.autoconnect,
            })
            .collect();
        nu.set_saved(ModelRc::from(Rc::new(VecModel::from(saved))));
    }

    fn push_bt(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let st = self.bt_state.borrow();
        let bu = ui.global::<BtUi>();
        bu.set_daemon_ok(self.bt_ok.get());
        bu.set_available(st.available);
        bu.set_powered(st.powered);
        bu.set_scanning(st.scanning);
        bu.set_discoverable(st.discoverable);
        bu.set_adapter_name(ss(&st.adapter_name));
        bu.set_adapter_address(ss(&st.adapter_address));

        let mut details = String::new();
        let err_msg = if !st.error.is_empty() {
            details = technical(&st.error_detail);
            if !st.error_name.is_empty() {
                fill(&tr("Could not connect to {name}. Is it on, near and in pairing mode?"), &[("name", &st.error_name)])
            } else {
                tr("That did not work. Try again.")
            }
        } else {
            String::new()
        };
        bu.set_error_details(ss(details));
        bu.set_error(ss(err_msg));

        if let Some(ask) = &st.ask {
            let prompt = match ask.kind.as_str() {
                "show" => fill(&tr("Type this code on {name} and press Enter there."), &[("name", &ask.name)]),
                "pin" | "passkey" => fill(&tr("{name} asks for its PIN code."), &[("name", &ask.name)]),
                _ if !ask.code.is_empty() => fill(&tr("Does {name} show the same code?"), &[("name", &ask.name)]),
                _ => fill(&tr("Pair with {name}?"), &[("name", &ask.name)]),
            };
            bu.set_has_ask(true);
            bu.set_ask_kind(ss(&ask.kind));
            bu.set_ask_name(ss(&ask.name));
            bu.set_ask_code(ss(&ask.code));
            bu.set_ask_prompt(ss(prompt));
        } else {
            bu.set_has_ask(false);
            bu.set_ask_kind(ss(""));
            bu.set_ask_name(ss(""));
            bu.set_ask_code(ss(""));
            bu.set_ask_prompt(ss(""));
        }

        let devices: Vec<BtDevItem> = st
            .devices
            .iter()
            .map(|d| {
                let sub = if d.busy {
                    tr("Connecting…")
                } else {
                    let mut parts = vec![];
                    if d.connected {
                        parts.push(tr("Connected"));
                    } else if d.paired {
                        parts.push(tr("Paired"));
                    }
                    if let Some(bat) = d.battery {
                        parts.push(fill(&tr("battery {n}%"), &[("n", &bat.to_string())]));
                    }
                    parts.join(" · ")
                };
                BtDevItem {
                    address: ss(&d.address),
                    name: ss(&d.name),
                    kind_tag: ss(bt_kind_tag(&d.icon)),
                    paired: d.paired,
                    connected: d.connected,
                    busy: d.busy,
                    battery: d.battery.map(|b| b as i32).unwrap_or(-1),
                    sub: ss(sub),
                }
            })
            .collect();
        bu.set_devices(ModelRc::from(Rc::new(VecModel::from(devices))));
    }
}
