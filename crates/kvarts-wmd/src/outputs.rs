//! Screens: `Command::Outputs` / `Command::ConfigureOutputs` on wm.sock, plus KWin brightness.
//! Speaks directly to KWin over `kde_output_device_v2`, `kde_output_order_v1`, and
//! `kde_output_management_v2` (no `kscreen-doctor` / `libkscreen` dependency).
use kvarts_proto::{Event, Output, OutputMode, Picture};
use std::collections::HashMap;
use tokio::sync::broadcast;
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::wl_registry,
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};
use crate::plasma_out::{
    device::{
        kde_output_device_mode_v2::{self, KdeOutputDeviceModeV2},
        kde_output_device_registry_v2::{self, KdeOutputDeviceRegistryV2},
        kde_output_device_v2::{self, Capability, KdeOutputDeviceV2, RgbRange as DevRgbRange, VrrPolicy as DevVrrPolicy},
    },
    management::{
        kde_output_configuration_v2::{self, KdeOutputConfigurationV2, RgbRange as CfgRgbRange, VrrPolicy as CfgVrrPolicy},
        kde_output_management_v2::KdeOutputManagementV2,
    },
};
use wayland_protocols_plasma::output_order::v1::client::kde_output_order_v1::{self, KdeOutputOrderV1};

fn transform_name(code: i32) -> &'static str {
    match code {
        1 => "left",
        2 => "inverted",
        3 => "right",
        _ => "none",
    }
}

fn transform_code(name: &str) -> i32 {
    match name {
        "left" => 1,
        "inverted" => 2,
        "right" => 3,
        _ => 0,
    }
}

fn vrr_name(v: WEnum<DevVrrPolicy>) -> Option<String> {
    match v.into_result().ok()? {
        DevVrrPolicy::Never => Some("never".into()),
        DevVrrPolicy::Always => Some("always".into()),
        DevVrrPolicy::Automatic => Some("automatic".into()),
    }
}

fn vrr_code(name: &str) -> Option<CfgVrrPolicy> {
    match name {
        "never" => Some(CfgVrrPolicy::Never),
        "always" => Some(CfgVrrPolicy::Always),
        "automatic" => Some(CfgVrrPolicy::Automatic),
        _ => None,
    }
}

fn rgb_name(v: WEnum<DevRgbRange>) -> Option<String> {
    match v.into_result().ok()? {
        DevRgbRange::Automatic => Some("automatic".into()),
        DevRgbRange::Full => Some("full".into()),
        DevRgbRange::Limited => Some("limited".into()),
    }
}

fn rgb_code(name: &str) -> Option<CfgRgbRange> {
    match name {
        "automatic" => Some(CfgRgbRange::Automatic),
        "full" => Some(CfgRgbRange::Full),
        "limited" => Some(CfgRgbRange::Limited),
        _ => None,
    }
}

fn mode_id(w: i32, h: i32, refresh_mhz: i32) -> String {
    format!("{w}x{h}-{refresh_mhz}")
}

/// "Manufacturer Model" from the connector's EDID (/sys/class/drm/card*-NAME/edid)
fn edid_name(conn: &str) -> Option<String> {
    let dir = std::fs::read_dir("/sys/class/drm").ok()?;
    let path = dir.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once('-')).is_some_and(|(_, c)| c == conn)
    })?;
    let e = std::fs::read(path.join("edid")).ok()?;
    if e.len() < 128 {
        return None;
    }
    let mut model = None;
    for off in [54usize, 72, 90, 108] {
        let d = &e[off..off + 18];
        if d[0] == 0 && d[1] == 0 && d[3] == 0xFC {
            let s: String = d[5..18].iter().take_while(|&&b| b != 0x0A).map(|&b| b as char).collect();
            model = Some(s.trim().to_string());
        }
    }
    // PNP id: three 5-bit letters
    let v = u16::from_be_bytes([e[8], e[9]]);
    let pnp: String = [(v >> 10) & 31, (v >> 5) & 31, v & 31].iter().map(|&c| (b'A' + c as u8 - 1) as char).collect();
    let maker = std::fs::read_to_string("/usr/share/hwdata/pnp.ids")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix(&format!("{pnp}\t")).map(str::to_owned)))
        .unwrap_or(pnp);
    Some(match model {
        Some(m) if !m.is_empty() => format!("{maker} {m}"),
        _ => maker,
    })
}

#[derive(Default)]
struct RawMode {
    obj: Option<KdeOutputDeviceModeV2>,
    w: i32,
    h: i32,
    refresh_mhz: i32,
    removed: bool,
}

#[derive(Default)]
struct RawDevice {
    obj: Option<KdeOutputDeviceV2>,
    name: String,
    make: String,
    model: String,
    enabled: bool,
    x: i32,
    y: i32,
    scale: f64,
    transform: i32,
    current_mode: Option<wayland_client::backend::ObjectId>,
    modes: Vec<RawMode>,
    caps: u32,
    hdr: Option<bool>,
    wcg: Option<bool>,
    sdr_brightness: Option<u32>,
    brightness: Option<u32>,
    vrr: Option<String>,
    rgb_range: Option<String>,
}

struct WlState {
    devices: Vec<RawDevice>,
    order_pending: Vec<String>,
    order: Vec<String>,
    apply_result: Option<bool>,
}

impl WlState {
    fn new() -> Self {
        Self { devices: vec![], order_pending: vec![], order: vec![], apply_result: None }
    }

    fn add(&mut self, obj: KdeOutputDeviceV2) {
        self.devices.push(RawDevice { obj: Some(obj), scale: 1.0, ..Default::default() });
    }
}

/// KWin 6.8+: the screens come as `output` events of this global, not as globals of their own
impl Dispatch<KdeOutputDeviceRegistryV2, ()> for WlState {
    fn event(
        st: &mut Self,
        _: &KdeOutputDeviceRegistryV2,
        event: kde_output_device_registry_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let kde_output_device_registry_v2::Event::Output { output } = event {
            st.add(output);
        }
    }

    wayland_client::event_created_child!(WlState, KdeOutputDeviceRegistryV2, [
        kde_output_device_registry_v2::EVT_OUTPUT_OPCODE => (KdeOutputDeviceV2, ()),
    ]);
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WlState {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(WlState: ignore KdeOutputManagementV2);

impl Dispatch<KdeOutputOrderV1, ()> for WlState {
    fn event(
        st: &mut Self,
        _: &KdeOutputOrderV1,
        event: kde_output_order_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            kde_output_order_v1::Event::Output { output_name } => st.order_pending.push(output_name),
            kde_output_order_v1::Event::Done => {
                st.order = std::mem::take(&mut st.order_pending);
            }
            _ => {}
        }
    }
}

impl Dispatch<KdeOutputDeviceV2, ()> for WlState {
    fn event(
        st: &mut Self,
        proxy: &KdeOutputDeviceV2,
        event: kde_output_device_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = proxy.id();
        let Some(dev) = st.devices.iter_mut().find(|d| d.obj.as_ref().is_some_and(|o| o.id() == id)) else { return };
        match event {
            kde_output_device_v2::Event::Geometry { x, y, make, model, transform, .. } => {
                dev.x = x;
                dev.y = y;
                dev.make = make;
                dev.model = model;
                dev.transform = transform;
            }
            kde_output_device_v2::Event::Name { name } => dev.name = name,
            // unplugged: dropped from the list
            kde_output_device_v2::Event::Removed => dev.name.clear(),
            kde_output_device_v2::Event::Enabled { enabled } => dev.enabled = enabled != 0,
            kde_output_device_v2::Event::Scale { factor } => dev.scale = factor,
            kde_output_device_v2::Event::Mode { mode } => {
                dev.modes.push(RawMode { obj: Some(mode), ..Default::default() });
            }
            kde_output_device_v2::Event::CurrentMode { mode } => {
                dev.current_mode = Some(mode.id());
            }
            kde_output_device_v2::Event::Capabilities { flags } => {
                dev.caps = u32::from(flags);
            }
            kde_output_device_v2::Event::HighDynamicRange { hdr_enabled } => {
                dev.hdr = Some(hdr_enabled != 0);
            }
            kde_output_device_v2::Event::WideColorGamut { wcg_enabled } => {
                dev.wcg = Some(wcg_enabled != 0);
            }
            kde_output_device_v2::Event::SdrBrightness { sdr_brightness } => {
                dev.sdr_brightness = Some(sdr_brightness);
            }
            kde_output_device_v2::Event::Brightness { brightness } => {
                dev.brightness = Some(((brightness as f64) / 100.0).round().clamp(0.0, 100.0) as u32);
            }
            kde_output_device_v2::Event::VrrPolicy { vrr_policy } => {
                dev.vrr = vrr_name(vrr_policy);
            }
            kde_output_device_v2::Event::RgbRange { rgb_range } => {
                dev.rgb_range = rgb_name(rgb_range);
            }
            _ => {}
        }
    }

    wayland_client::event_created_child!(WlState, KdeOutputDeviceV2, [
        kde_output_device_v2::EVT_MODE_OPCODE => (KdeOutputDeviceModeV2, ()),
    ]);
}

impl Dispatch<KdeOutputDeviceModeV2, ()> for WlState {
    fn event(
        st: &mut Self,
        proxy: &KdeOutputDeviceModeV2,
        event: kde_output_device_mode_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = proxy.id();
        for dev in &mut st.devices {
            if let Some(m) = dev.modes.iter_mut().find(|m| m.obj.as_ref().is_some_and(|o| o.id() == id)) {
                match event {
                    kde_output_device_mode_v2::Event::Size { width, height } => {
                        m.w = width;
                        m.h = height;
                    }
                    kde_output_device_mode_v2::Event::Refresh { refresh } => {
                        m.refresh_mhz = refresh;
                    }
                    kde_output_device_mode_v2::Event::Removed => {
                        m.removed = true;
                    }
                    _ => {}
                }
                return;
            }
        }
    }
}

impl Dispatch<KdeOutputConfigurationV2, ()> for WlState {
    fn event(
        st: &mut Self,
        _: &KdeOutputConfigurationV2,
        event: kde_output_configuration_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            kde_output_configuration_v2::Event::Applied => st.apply_result = Some(true),
            kde_output_configuration_v2::Event::Failed => st.apply_result = Some(false),
            kde_output_configuration_v2::Event::FailureReason { reason } => {
                eprintln!("kvarts-wmd: output configuration failed: {reason}");
                st.apply_result = Some(false);
            }
        }
    }
}

fn connect_and_query(need_mgmt: bool) -> Result<(Connection, EventQueue<WlState>, WlState, Option<KdeOutputManagementV2>), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("wayland connect: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<WlState>(&conn).map_err(|e| format!("registry: {e}"))?;
    let qh = queue.handle();

    let mgmt = if need_mgmt {
        let m: KdeOutputManagementV2 = globals
            .bind(&qh, 1..=12, ())
            .map_err(|e| format!("kde_output_management_v2: {e}"))?;
        Some(m)
    } else {
        None
    };

    let order: Option<KdeOutputOrderV1> = globals.bind(&qh, 1..=1, ()).ok();

    let mut st = WlState::new();
    let registry: Option<KdeOutputDeviceRegistryV2> = globals.bind(&qh, 21..=26, ()).ok();
    if registry.is_none() {
        // KWin before 6.8: every screen is a global of its own
        let dev_globals: Vec<(u32, u32)> = globals.contents().with_list(|list| {
            list.iter()
                .filter(|g| g.interface == KdeOutputDeviceV2::interface().name)
                .map(|g| (g.name, g.version.min(20)))
                .collect()
        });
        for (name, ver) in dev_globals {
            st.add(globals.registry().bind::<KdeOutputDeviceV2, _, _>(name, ver, &qh, ()));
        }
    }

    // Roundtrips: the registry announces the devices, they send their state (with mode new_ids), the modes
    // send size and refresh.
    for n in 1..=3 {
        queue.roundtrip(&mut st).map_err(|e| format!("roundtrip {n}: {e}"))?;
    }
    if let Some(ord) = order {
        ord.destroy();
    }
    Ok((conn, queue, st, mgmt))
}

fn build_outputs(st: &WlState, title_of: impl Fn(&str) -> Option<String>) -> Vec<Output> {
    let prio_map: HashMap<&str, u32> = st.order.iter().enumerate().map(|(i, n)| (n.as_str(), (i + 1) as u32)).collect();
    let mut v: Vec<Output> = st
        .devices
        .iter()
        .filter(|d| !d.name.is_empty())
        .map(|d| {
            let mut modes = vec![];
            let mut current = String::new();
            for m in &d.modes {
                if m.removed || m.w <= 0 || m.h <= 0 {
                    continue;
                }
                let id = mode_id(m.w, m.h, m.refresh_mhz);
                if d.current_mode.as_ref().is_some_and(|cid| m.obj.as_ref().is_some_and(|o| &o.id() == cid)) {
                    current = id.clone();
                }
                modes.push(OutputMode {
                    id,
                    w: m.w,
                    h: m.h,
                    hz: if m.refresh_mhz > 0 { m.refresh_mhz as f64 / 1000.0 } else { 60.0 },
                });
            }
            let has = |c: Capability| (d.caps & c.bits()) != 0;
            let pic = Picture {
                hdr: if has(Capability::HighDynamicRange) { d.hdr } else { None },
                wcg: if has(Capability::WideColorGamut) { d.wcg } else { None },
                sdr_brightness: if has(Capability::HighDynamicRange) { d.sdr_brightness } else { None },
                brightness: if has(Capability::Brightness) { d.brightness } else { None },
                vrr: if has(Capability::Vrr) { d.vrr.clone() } else { None },
                rgb_range: if has(Capability::RgbRange) { d.rgb_range.clone() } else { None },
            };
            let fallback_title = match (d.make.trim(), d.model.trim()) {
                ("", "") => d.name.clone(),
                ("", m) => m.to_string(),
                (mk, "") => mk.to_string(),
                (mk, m) => format!("{mk} {m}"),
            };
            let title = title_of(&d.name).unwrap_or(fallback_title);
            Output {
                title,
                name: d.name.clone(),
                enabled: d.enabled,
                x: d.x,
                y: d.y,
                mode: current,
                scale: if d.scale > 0.0 { d.scale } else { 1.0 },
                rotation: transform_name(d.transform).into(),
                priority: prio_map.get(d.name.as_str()).copied().unwrap_or(0),
                modes,
                picture: pic,
            }
        })
        .collect();
    v.sort_by_key(|o| (if o.priority > 0 { o.priority } else { u32::MAX }, o.x, o.y));
    v
}

/// connected screens: the primary first, then left to right
pub async fn read() -> Vec<Output> {
    tokio::task::spawn_blocking(|| match connect_and_query(false) {
        Ok((_, _, st, _)) => build_outputs(&st, edid_name),
        Err(e) => {
            eprintln!("kvarts-wmd: outputs read: {e}");
            vec![]
        }
    })
    .await
    .unwrap_or_default()
}

/// assign 1-based priorities for enabled outputs (primary stays 1, others 2, 3, ...)
/// Where the screen lies in the global logical space; None while its mode is not known
pub fn frame(o: &Output) -> Option<kvarts_proto::Frame> {
    let m = o.modes.iter().find(|m| m.id == o.mode)?;
    let (w, h) = if matches!(o.rotation.as_str(), "left" | "right") { (m.h, m.w) } else { (m.w, m.h) };
    let scale = if o.scale > 0.0 { o.scale } else { 1.0 };
    let px = |v: i32| (v as f64 / scale).round() as i32;
    Some(kvarts_proto::Frame { x: o.x, y: o.y, w: px(w), h: px(h) })
}

fn assign_priorities(outs: &[Output]) -> Vec<(usize, u32)> {
    let mut prio = 2u32;
    outs.iter()
        .enumerate()
        .filter(|(_, o)| o.enabled)
        .map(|(i, o)| {
            let p = if o.priority == 1 {
                1
            } else {
                let cur = prio;
                prio += 1;
                cur
            };
            (i, p)
        })
        .collect()
}

/// names, modes and rotations come from a socket client: allow only well-formed values
fn sane(outs: &[Output]) -> bool {
    let ok = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
    outs.iter().all(|o| {
        o.picture.vrr.as_deref().is_none_or(ok)
            && o.picture.rgb_range.as_deref().is_none_or(ok)
            && ok(&o.name)
            && !o.name.is_empty()
            && ok(&o.mode)
            && matches!(o.rotation.as_str(), "none" | "left" | "inverted" | "right")
            && o.scale.is_finite()
            && o.scale > 0.0
    })
}

fn apply_sync(outs: &[Output]) -> bool {
    let (conn, mut queue, mut st, mgmt) = match connect_and_query(true) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("kvarts-wmd: outputs apply: {e}");
            return false;
        }
    };
    let Some(mgmt) = mgmt else { return false };
    let qh = queue.handle();
    let cfg = mgmt.create_configuration(&qh, ());
    let ver = cfg.version();
    let prios: HashMap<usize, u32> = assign_priorities(outs).into_iter().collect();

    for (idx, o) in outs.iter().enumerate() {
        let Some(dev) = st.devices.iter().find(|d| d.name == o.name) else { continue };
        let Some(ref dev_obj) = dev.obj else { continue };
        if !o.enabled {
            cfg.enable(dev_obj, 0);
            continue;
        }
        cfg.enable(dev_obj, 1);
        if !o.mode.is_empty() {
            if let Some(m) = dev.modes.iter().find(|m| !m.removed && mode_id(m.w, m.h, m.refresh_mhz) == o.mode) {
                if let Some(ref mode_obj) = m.obj {
                    cfg.mode(dev_obj, mode_obj);
                }
            }
        }
        cfg.scale(dev_obj, (o.scale * 100.0).round() / 100.0);
        cfg.transform(dev_obj, transform_code(&o.rotation));
        cfg.position(dev_obj, o.x, o.y);

        let pic = &o.picture;
        if ver >= 4 {
            if let Some(v) = pic.hdr {
                cfg.set_high_dynamic_range(dev_obj, u32::from(v));
            }
            if let Some(v) = pic.wcg {
                cfg.set_wide_color_gamut(dev_obj, u32::from(v));
            }
            if let (Some(true), Some(v)) = (pic.hdr, pic.sdr_brightness) {
                cfg.set_sdr_brightness(dev_obj, v);
            }
        }
        if ver >= 9 {
            if let (true, Some(v)) = (pic.hdr != Some(false), pic.brightness) {
                cfg.set_brightness(dev_obj, v.min(100) * 100);
            }
        }
        if let Some(v) = pic.vrr.as_deref().and_then(vrr_code) {
            cfg.set_vrr_policy(dev_obj, v);
        }
        if let Some(v) = pic.rgb_range.as_deref().and_then(rgb_code) {
            cfg.set_rgb_range(dev_obj, v);
        }
        if ver >= 3 {
            if let Some(&p) = prios.get(&idx) {
                cfg.set_priority(dev_obj, p);
            }
        }
    }

    cfg.apply();
    let _ = conn.flush();
    for _ in 0..8 {
        if st.apply_result.is_some() {
            break;
        }
        if queue.roundtrip(&mut st).is_err() {
            break;
        }
    }
    cfg.destroy();
    let _ = conn.flush();
    st.apply_result.unwrap_or(false)
}

pub async fn apply(outs: &[Output]) -> bool {
    if !sane(outs) {
        eprintln!("kvarts-wmd: refusing a malformed output layout");
        return false;
    }
    let outs = outs.to_vec();
    tokio::task::spawn_blocking(move || apply_sync(&outs)).await.unwrap_or(false)
}

/// Set brightness (0..=100%) on a single output via `kde_output_management_v2` (replaces `kscreen-doctor`).
pub async fn set_brightness(output_name: &str, percent: u32) -> bool {
    let name = output_name.to_string();
    tokio::task::spawn_blocking(move || {
        let (conn, mut queue, mut st, mgmt) = match connect_and_query(true) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("kvarts-wmd: set_brightness: {e}");
                return false;
            }
        };
        let Some(mgmt) = mgmt else { return false };
        let Some(dev) = st.devices.iter().find(|d| d.name == name) else { return false };
        let Some(ref dev_obj) = dev.obj else { return false };
        let qh = queue.handle();
        let cfg = mgmt.create_configuration(&qh, ());
        if cfg.version() < 9 {
            cfg.destroy();
            return false;
        }
        cfg.set_brightness(dev_obj, percent.min(100) * 100);
        cfg.apply();
        let _ = conn.flush();
        for _ in 0..8 {
            if st.apply_result.is_some() {
                break;
            }
            if queue.roundtrip(&mut st).is_err() {
                break;
            }
        }
        cfg.destroy();
        let _ = conn.flush();
        st.apply_result.unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

pub fn send_outputs(events: broadcast::Sender<Event>) {
    tokio::spawn(async move {
        let _ = events.send(Event::Outputs { outputs: read().await });
    });
}

pub fn configure(events: broadcast::Sender<Event>, outs: Vec<Output>) {
    tokio::spawn(async move {
        let ok = apply(&outs).await;
        answer(&events, ok).await;
    });
}

async fn answer(events: &broadcast::Sender<Event>, ok: bool) {
    let _ = events.send(Event::OutputsApplied { ok });
    let _ = events.send(Event::Outputs { outputs: read().await });
}

/// A layout on trial: what was there before comes back unless it is kept in time. It is led from here, so the
/// screens come back even when the window that asked is gone or cannot be seen.
#[derive(Default)]
struct Trial {
    before: Option<Vec<Output>>,
    /// grows with every change, so that the time of an earlier trial runs out unheeded
    round: u64,
}

impl Trial {
    /// `now` is on screen and something else goes there; the number of this trial. While one already waits, its way
    /// back stays: a layout nobody has confirmed is never what we return to.
    fn start(&mut self, now: Vec<Output>) -> u64 {
        self.before.get_or_insert(now);
        self.round += 1;
        self.round
    }
    fn waiting(&self) -> bool {
        self.before.is_some()
    }
    fn keep(&mut self) {
        self.before = None;
        self.round += 1;
    }
    /// the answer "go back": what to apply, if anything still waits
    fn back(&mut self) -> Option<Vec<Output>> {
        self.round += 1;
        self.before.take()
    }
    /// the time of trial `round` is over: what to apply, unless it was answered or replaced
    fn expire(&mut self, round: u64) -> Option<Vec<Output>> {
        if round == self.round { self.before.take() } else { None }
    }
}

/// held while the screens are being changed, so a trial and its end never cross
static TRIAL: std::sync::LazyLock<tokio::sync::Mutex<Trial>> = std::sync::LazyLock::new(Default::default);

pub fn try_out(events: broadcast::Sender<Event>, outs: Vec<Output>, seconds: u32) {
    tokio::spawn(async move {
        let mut trial = TRIAL.lock().await;
        let now = read().await;
        // without knowing the way back nothing is tried
        if now.is_empty() {
            return answer(&events, false).await;
        }
        let fresh = !trial.waiting();
        let round = trial.start(now);
        let ok = apply(&outs).await;
        if !ok && fresh {
            trial.keep();
        } else {
            let events = events.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(seconds.clamp(5, 60).into())).await;
                let mut trial = TRIAL.lock().await;
                if let Some(before) = trial.expire(round) {
                    let ok = apply(&before).await;
                    answer(&events, ok).await;
                }
            });
        }
        drop(trial);
        answer(&events, ok).await;
    });
}

pub fn keep(events: broadcast::Sender<Event>, keep: bool) {
    tokio::spawn(async move {
        let mut trial = TRIAL.lock().await;
        let ok = if keep {
            // false: the time ran out first and the old layout is back
            let kept = trial.waiting();
            trial.keep();
            kept
        } else {
            match trial.back() {
                Some(before) => apply(&before).await,
                None => true,
            }
        };
        drop(trial);
        answer(&events, ok).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(name: &str) -> Output {
        Output { name: name.into(), enabled: true, mode: "1920x1080-60000".into(), scale: 1.0, rotation: "none".into(), ..Default::default() }
    }

    #[test]
    fn a_trial_goes_back_unless_it_is_kept() {
        let mut t = Trial::default();
        let first = t.start(vec![out("A")]);
        // a second try before an answer: the way back is still the confirmed layout, and the first clock is void
        let second = t.start(vec![out("B")]);
        assert_eq!(t.expire(first), None);
        assert_eq!(t.expire(second).map(|o| o[0].name.clone()), Some("A".into()));
        assert!(!t.waiting());

        let round = t.start(vec![out("A")]);
        t.keep();
        assert_eq!(t.expire(round), None, "a kept layout stays");
        assert_eq!(t.back(), None);

        let round = t.start(vec![out("A")]);
        assert!(t.back().is_some(), "\"revert\" goes back at once");
        assert_eq!(t.expire(round), None, "and only once");
    }

    #[test]
    fn transform_roundtrip() {
        for (code, name) in [(0, "none"), (1, "left"), (2, "inverted"), (3, "right")] {
            assert_eq!(transform_name(code), name);
            assert_eq!(transform_code(name), code);
        }
        assert_eq!(transform_name(99), "none");
        assert_eq!(transform_code("unknown"), 0);
    }

    #[test]
    fn vrr_and_rgb_codes() {
        assert_eq!(vrr_code("never"), Some(CfgVrrPolicy::Never));
        assert_eq!(vrr_code("always"), Some(CfgVrrPolicy::Always));
        assert_eq!(vrr_code("automatic"), Some(CfgVrrPolicy::Automatic));
        assert_eq!(vrr_code("bogus"), None);
        assert_eq!(rgb_code("automatic"), Some(CfgRgbRange::Automatic));
        assert_eq!(rgb_code("full"), Some(CfgRgbRange::Full));
        assert_eq!(rgb_code("limited"), Some(CfgRgbRange::Limited));
        assert_eq!(rgb_code("bogus"), None);
    }

    #[test]
    fn build_outputs_orders_primary_first_and_filters_caps() {
        let mut st = WlState::new();
        st.devices.resize_with(3, RawDevice::default);
        st.order = vec!["P".into(), "S".into()];
        st.devices[0] = RawDevice {
            name: "R".into(),
            enabled: true,
            x: 1920,
            y: 0,
            scale: 1.0,
            transform: 3,
            modes: vec![RawMode { w: 1080, h: 1920, refresh_mhz: 60000, ..Default::default() }],
            ..Default::default()
        };
        st.devices[1] = RawDevice {
            name: "P".into(),
            enabled: true,
            x: 3840,
            y: 0,
            scale: 1.25,
            transform: 0,
            caps: (Capability::HighDynamicRange | Capability::Brightness | Capability::Vrr).bits(),
            hdr: Some(true),
            wcg: Some(true), // capability bit not set -> must be filtered out
            sdr_brightness: Some(250),
            brightness: Some(80),
            vrr: Some("automatic".into()),
            modes: vec![RawMode { w: 2560, h: 1440, refresh_mhz: 144000, ..Default::default() }],
            ..Default::default()
        };
        st.devices[2] = RawDevice {
            name: "S".into(),
            enabled: true,
            x: 0,
            y: 0,
            scale: 1.0,
            ..Default::default()
        };

        let v = build_outputs(&st, |n| (n == "P").then(|| "Acme Pro".into()));
        let names: Vec<_> = v.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["P", "S", "R"]);
        assert_eq!(v[0].title, "Acme Pro");
        assert_eq!(v[0].priority, 1);
        assert_eq!(v[0].picture.hdr, Some(true));
        assert_eq!(v[0].picture.wcg, None);
        assert_eq!(v[0].picture.sdr_brightness, Some(250));
        assert_eq!(v[0].picture.brightness, Some(80));
        assert_eq!(v[0].picture.vrr.as_deref(), Some("automatic"));
        assert_eq!(v[0].modes[0], OutputMode { id: "2560x1440-144000".into(), w: 2560, h: 1440, hz: 144.0 });
        assert_eq!(v[2].rotation, "right");
    }

    #[test]
    fn a_screen_on_its_side_has_its_sides_swapped() {
        let m = OutputMode { id: "m".into(), w: 3840, h: 2160, hz: 60.0 };
        let o = Output { x: 5, mode: "m".into(), scale: 1.5, rotation: "left".into(), modes: vec![m], ..out("A") };
        assert_eq!(frame(&o), Some(kvarts_proto::Frame { x: 5, y: 0, w: 1440, h: 2560 }));
        assert_eq!(frame(&Output { mode: "x".into(), ..o }), None);
    }

    #[test]
    fn priorities_are_renumbered_and_skip_disabled() {
        let mut a = out("A");
        a.enabled = false;
        let mut b = out("B");
        b.priority = 0;
        let mut c = out("C");
        c.priority = 1;
        let mut d = out("D");
        d.priority = 7;
        assert_eq!(assign_priorities(&[a, b, c, d]), vec![(1, 2), (2, 1), (3, 3)]);
    }

    #[test]
    fn sane_accepts_normal_and_rejects_malformed() {
        assert!(sane(&[out("DP-1"), out("HDMI-A-2")]));
        assert!(sane(&[]));
        for bad in ["", "DP 1", "a;b", "a$(x)", "a/b", "../x", "a\n"] {
            assert!(!sane(&[out(bad)]), "name {bad:?}");
        }
        let mut o = out("A");
        o.mode = "1 2".into();
        assert!(!sane(&[o]));
        let mut o = out("A");
        o.rotation = "up".into();
        assert!(!sane(&[o]));
        let mut o = out("A");
        o.scale = f64::NAN;
        assert!(!sane(&[o]));
        let mut o = out("A");
        o.scale = 0.0;
        assert!(!sane(&[o]));
        let mut o = out("A");
        o.picture.vrr = Some("a b".into());
        assert!(!sane(&[o]));
    }
}
