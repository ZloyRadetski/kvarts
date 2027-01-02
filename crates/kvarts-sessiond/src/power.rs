//! Power policy for `kvarts-sessiond`:
//! - laptop lid switch (`power.lid_ac`, `power.battery.lid`) via logind inhibitor + ACPI/UPower lid state
//! - power button (`power.button`) via logind `handle-power-key` inhibitor + `SessionCommand::PowerKey`
//! - screen dimming before turning off (`Stage::Dim`) via `/sys/class/backlight` + logind `SetBrightness`
//! - automatic power profile switching on battery (`power.battery.profile`) via `powerprofilesctl`
//! - low / critical battery notifications and critical action (`power.battery.low_pct`, `critical_pct`, `critical_action`)
use crate::{dpms, idle, notify, tr};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::Path,
    process::Command,
    sync::{Arc, Mutex},
};
use zbus::zvariant::OwnedFd;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub button: String,
    pub lid_ac: String,
    pub lid_battery: String,
    pub battery_profile: String,
    pub low_pct: u8,
    pub critical_pct: u8,
    pub critical_action: String,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            button: "menu".into(),
            lid_ac: "suspend".into(),
            lid_battery: "suspend".into(),
            battery_profile: "keep".into(),
            low_pct: 15,
            critical_pct: 5,
            critical_action: "hibernate".into(),
        }
    }
}

impl Policy {
    pub fn from_snapshot(values: &Value) -> Self {
        let p = &values["power"];
        let b = &p["battery"];
        let s = |v: &Value, def: &str| v.as_str().filter(|x| !x.is_empty()).unwrap_or(def).to_string();
        let u = |v: &Value, def: u8, lo: u8, hi: u8| v.as_u64().map(|n| n.clamp(lo as u64, hi as u64) as u8).unwrap_or(def);
        Self {
            button: s(&p["button"], "menu"),
            lid_ac: s(&p["lid_ac"], "suspend"),
            lid_battery: s(&b["lid"], "suspend"),
            battery_profile: s(&b["profile"], "keep"),
            low_pct: u(&b["low_pct"], 15, 5, 50),
            critical_pct: u(&b["critical_pct"], 5, 1, 25),
            critical_action: s(&b["critical_action"], "hibernate"),
        }
    }

    pub fn lid_action(&self, on_battery: bool) -> &str {
        if on_battery { &self.lid_battery } else { &self.lid_ac }
    }

    pub fn wants_power_key_inhibit(&self) -> bool {
        self.button != "poweroff"
    }

    pub fn wants_lid_inhibit(&self, has_battery: bool) -> bool {
        has_battery && (self.lid_ac != "suspend" || self.lid_battery != "suspend")
    }
}

/// Carry out a named power action (`menu`, `poweroff`, `suspend`, `hibernate`, `lock`, `screen_off`, `ignore`).
pub fn execute_action(action: &str) {
    let argv: &[&str] = match action {
        "menu" => &["kvarts-ctl", "session-menu", "toggle"],
        "poweroff" => &["systemctl", "poweroff"],
        "suspend" => &["systemctl", "suspend"],
        "hibernate" => &["systemctl", "hibernate"],
        "lock" => &["loginctl", "lock-session"],
        "screen_off" => {
            std::thread::spawn(|| {
                if let Err(e) = dpms::set(false) {
                    eprintln!("kvarts-sessiond: lid screen_off: {e}");
                }
            });
            return;
        }
        _ => return,
    };
    eprintln!("kvarts-sessiond: power action {action}");
    if let Ok(mut ch) = Command::new(argv[0]).args(&argv[1..]).spawn() {
        std::thread::spawn(move || { let _ = ch.wait(); });
    }
}

// ---- logind inhibitors (handle-power-key, handle-lid-switch) --------------------------------

#[derive(Default)]
pub struct Inhibitors {
    what: String,
    _fd: Option<OwnedFd>,
}

impl Inhibitors {
    /// Update held logind inhibitors when policy changes. Dropping `_fd` releases the lock immediately.
    pub async fn sync(&mut self, policy: &Policy, has_battery: bool) {
        let mut parts = vec![];
        if policy.wants_power_key_inhibit() {
            parts.push("handle-power-key");
        }
        if policy.wants_lid_inhibit(has_battery) {
            parts.push("handle-lid-switch");
        }
        let want = parts.join(":");
        if want == self.what {
            return;
        }
        self._fd = None;
        self.what = want.clone();
        if want.is_empty() {
            return;
        }
        let Ok(bus) = zbus::Connection::system().await else { return };
        let r = bus
            .call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1",
                Some("org.freedesktop.login1.Manager"),
                "Inhibit",
                &(&want, "Kvarts", "Configured in Kvarts Settings", "block"),
            )
            .await;
        match r.and_then(|m| m.body().deserialize::<OwnedFd>()) {
            Ok(fd) => self._fd = Some(fd),
            Err(e) => {
                eprintln!("kvarts-sessiond: logind inhibit ({want}): {e}");
                self.what.clear();
            }
        }
    }
}

// ---- screen dimmer (Stage::Dim) -------------------------------------------------------------

const BACKLIGHT: &str = "/sys/class/backlight";

/// Target dimmed brightness: 20% of current, clamped to at least 1 (or 5% of max).
pub fn dimmed_value(now: u32, max: u32) -> u32 {
    if max == 0 || now == 0 {
        return 0;
    }
    let floor = (max / 20).max(1);
    (now / 5).max(floor).min(now)
}

#[derive(Default)]
pub struct Dimmer {
    saved: HashMap<String, u32>,
}

impl Dimmer {
    pub fn dim(&mut self) {
        if !self.saved.is_empty() {
            return;
        }
        for e in std::fs::read_dir(BACKLIGHT).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let p = e.path();
            let read = |f: &str| std::fs::read_to_string(p.join(f)).ok()?.trim().parse::<u32>().ok();
            let (Some(now), Some(max)) = (read("brightness"), read("max_brightness")) else { continue };
            let target = dimmed_value(now, max);
            if target < now {
                self.saved.insert(name.clone(), now);
                set_backlight(name, target);
            }
        }
    }

    pub fn restore(&mut self) {
        for (name, val) in self.saved.drain() {
            set_backlight(name, val);
        }
    }
}

fn set_backlight(name: String, val: u32) {
    tokio::spawn(async move {
        let Ok(conn) = zbus::Connection::system().await else { return };
        let _ = conn
            .call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1/session/auto",
                Some("org.freedesktop.login1.Session"),
                "SetBrightness",
                &("backlight", name.as_str(), val),
            )
            .await;
    });
}

// ---- lid & battery monitor ------------------------------------------------------------------

/// Read ACPI lid state (`/proc/acpi/button/lid/*/state`): Some(true) = closed, Some(false) = open.
fn read_lid_closed(dir: &Path) -> Option<bool> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        if let Ok(text) = std::fs::read_to_string(e.path().join("state")) {
            let low = text.to_lowercase();
            if low.contains("closed") {
                return Some(true);
            }
            if low.contains("open") {
                return Some(false);
            }
        }
    }
    None
}

/// Read combined laptop battery percentage and whether it is discharging from `/sys/class/power_supply`.
pub fn battery_charge(dir: &Path) -> Option<(u8, bool)> {
    let mut caps = vec![];
    let mut discharging = false;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        let read = |f: &str| std::fs::read_to_string(p.join(f)).unwrap_or_default().trim().to_string();
        if read("type") != "Battery" || read("scope") == "Device" {
            continue;
        }
        if let Ok(c) = read("capacity").parse::<u8>() {
            caps.push(c.min(100));
        }
        if read("status").eq_ignore_ascii_case("discharging") {
            discharging = true;
        }
    }
    if caps.is_empty() {
        return None;
    }
    let avg = (caps.iter().map(|&c| u32::from(c)).sum::<u32>() / caps.len() as u32) as u8;
    Some((avg, discharging))
}

#[derive(Debug, Default)]
pub struct Monitor {
    last_lid: Option<bool>,
    last_on_battery: Option<bool>,
    saved_ac_profile: Option<String>,
    warned_low: bool,
    acted_critical: bool,
}

impl Monitor {
    /// Periodic check (lid transitions, AC/battery profile switching, low/critical battery alerts).
    pub fn poll(&mut self, policy: &Policy, supply: &Path, acpi_lid: &Path) {
        let (has_bat, on_battery) = idle::battery(supply);
        if !has_bat {
            return;
        }

        // 1. Lid closed edge trigger
        if let Some(closed) = read_lid_closed(acpi_lid) {
            if self.last_lid == Some(false) && closed {
                let act = policy.lid_action(on_battery);
                // When logind is inhibited, we carry out the configured action ourselves
                if policy.wants_lid_inhibit(true) {
                    execute_action(act);
                }
            }
            self.last_lid = Some(closed);
        }

        // 2. Automatic power profile on battery transition
        if self.last_on_battery != Some(on_battery) {
            let prev = self.last_on_battery;
            self.last_on_battery = Some(on_battery);
            if prev.is_some() && policy.battery_profile != "keep" {
                if on_battery {
                    let cur = Command::new("powerprofilesctl").arg("get").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
                    self.saved_ac_profile = cur.filter(|s| !s.is_empty());
                    set_power_profile(&policy.battery_profile);
                } else if let Some(prev_prof) = self.saved_ac_profile.take() {
                    set_power_profile(&prev_prof);
                }
            }
        }

        // 3. Low & critical battery thresholds
        let Some((pct, discharging)) = battery_charge(supply) else { return };
        if !discharging {
            self.warned_low = false;
            self.acted_critical = false;
            return;
        }
        if pct <= policy.critical_pct && !self.acted_critical {
            self.acted_critical = true;
            self.warned_low = true;
            let body = tr("Battery critically low ({pct}%). Plug in power.").replace("{pct}", &pct.to_string());
            notify(&tr("Critical battery"), &body);
            if policy.critical_action != "ignore" {
                execute_action(&policy.critical_action);
            }
        } else if pct <= policy.low_pct && !self.warned_low {
            self.warned_low = true;
            let body = tr("Battery level is at {pct}%.").replace("{pct}", &pct.to_string());
            notify(&tr("Low battery"), &body);
        }
    }
}

fn set_power_profile(name: &str) {
    if !matches!(name, "performance" | "balanced" | "power-saver") {
        return;
    }
    let name = name.to_string();
    std::thread::spawn(move || {
        let _ = Command::new("powerprofilesctl").args(["set", &name]).status();
    });
}

pub type SharedPolicy = Arc<Mutex<Policy>>;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn policy_defaults_and_overrides() {
        let def = Policy::from_snapshot(&json!({}));
        assert_eq!(def.button, "menu");
        assert_eq!(def.lid_action(false), "suspend");
        assert_eq!(def.lid_action(true), "suspend");
        assert!(def.wants_power_key_inhibit());
        assert!(!def.wants_lid_inhibit(true));

        let custom = Policy::from_snapshot(&json!({
            "power": {
                "button": "poweroff",
                "lid_ac": "ignore",
                "battery": { "lid": "hibernate", "profile": "power-saver", "low_pct": 20, "critical_pct": 7, "critical_action": "suspend" }
            }
        }));
        assert!(!custom.wants_power_key_inhibit());
        assert!(custom.wants_lid_inhibit(true));
        assert!(!custom.wants_lid_inhibit(false));
        assert_eq!(custom.lid_action(false), "ignore");
        assert_eq!(custom.lid_action(true), "hibernate");
        assert_eq!((custom.low_pct, custom.critical_pct, custom.critical_action.as_str()), (20, 7, "suspend"));
    }

    #[test]
    fn dimmed_brightness_lowers_safely() {
        assert_eq!(dimmed_value(1000, 1000), 200);
        assert_eq!(dimmed_value(100, 1000), 50);
        assert_eq!(dimmed_value(10, 1000), 10); // never raises brightness when already very dim
        assert_eq!(dimmed_value(0, 1000), 0);
    }

    #[test]
    fn battery_charge_reads_laptop_batteries_only() {
        let dir = std::env::temp_dir().join(format!("kvarts-bat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |n: &str, f: &str, v: &str| {
            std::fs::create_dir_all(dir.join(n)).unwrap();
            std::fs::write(dir.join(n).join(f), v).unwrap();
        };
        put("mouse", "type", "Battery");
        put("mouse", "scope", "Device");
        put("mouse", "capacity", "10");
        put("BAT0", "type", "Battery");
        put("BAT0", "capacity", "42");
        put("BAT0", "status", "Discharging");
        assert_eq!(battery_charge(&dir), Some((42, true)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
