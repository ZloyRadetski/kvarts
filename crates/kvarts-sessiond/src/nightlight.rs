//! Custom-hours schedule for KWin's NightColor (which in KWin 6.8 only supports Constant and DarkLight).
//! Watches `display.night.*` from `config.sock` and toggles `kwinrc [NightColor] Active` when local time
//! crosses `display.night.from` or `display.night.to`.
use serde_json::Value;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub on: bool,
    pub custom: bool,
    pub temp: u32,
    pub from_min: u16,
    pub to_min: u16,
}

/// Parse `"HH:MM"` (24-hour clock) into minutes since midnight (`0..1440`).
pub fn parse_hhmm(s: &str) -> Option<u16> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u16 = h.parse().ok()?;
    let m: u16 = m.parse().ok()?;
    if h < 24 && m < 60 { Some(h * 60 + m) } else { None }
}

/// Whether `now_min` (`0..1440`) falls inside `[from_min, to_min)`, supporting overnight ranges like 21:00..07:00.
pub fn in_window(now_min: u16, from_min: u16, to_min: u16) -> bool {
    if from_min == to_min {
        return true;
    }
    if from_min < to_min {
        now_min >= from_min && now_min < to_min
    } else {
        now_min >= from_min || now_min < to_min
    }
}

/// Extract custom night-light settings from a `configd` snapshot.
pub fn from_snapshot(values: &Value) -> Schedule {
    let night = values.pointer("/display/night");
    let on = night.and_then(|n| n.get("on")).and_then(|v| v.as_bool()).unwrap_or(false);
    let mode = night.and_then(|n| n.get("mode")).and_then(|v| v.as_str()).unwrap_or("always");
    let temp = night.and_then(|n| n.get("temperature")).and_then(|v| v.as_u64()).unwrap_or(4500).clamp(1000, 6500) as u32;
    let from_min = night.and_then(|n| n.get("from")).and_then(|v| v.as_str()).and_then(parse_hhmm).unwrap_or(21 * 60);
    let to_min = night.and_then(|n| n.get("to")).and_then(|v| v.as_str()).and_then(parse_hhmm).unwrap_or(7 * 60);
    Schedule { on, custom: mode == "custom", temp, from_min, to_min }
}

unsafe extern "C" {
    fn tzset();
}

fn local_minutes() -> Option<u16> {
    // SAFETY: both pointers are to locals; localtime_r keeps none of them. tzset: the zone may have changed.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        tzset();
        (!libc::localtime_r(&now, &mut tm).is_null()).then_some((tm.tm_hour * 60 + tm.tm_min) as u16)
    }
}

#[derive(Default)]
pub struct Tracker {
    schedule: Option<Schedule>,
    last_applied: Option<(bool, u32)>,
}

impl Tracker {
    pub fn update(&mut self, values: &Value) {
        let s = from_snapshot(values);
        let changed = self.schedule.as_ref() != Some(&s);
        self.schedule = Some(s);
        if changed {
            // Reset last_applied if mode switched away from custom so re-entering custom always applies
            if self.schedule.as_ref().is_some_and(|s| !s.custom) {
                self.last_applied = None;
                return;
            }
            self.tick();
        }
    }

    pub fn needs_tick(&self) -> bool {
        self.schedule.as_ref().is_some_and(|s| s.custom && s.on)
    }

    pub fn tick(&mut self) {
        let Some(s) = &self.schedule else { return };
        if !s.custom {
            return;
        }
        let active = if !s.on {
            false
        } else {
            let Some(now) = local_minutes() else { return };
            in_window(now, s.from_min, s.to_min)
        };
        let desired = (active, s.temp);
        if self.last_applied == Some(desired) {
            return;
        }
        self.last_applied = Some(desired);
        let temp = s.temp.to_string();
        let active_str = if active { "true" } else { "false" };
        std::thread::spawn(move || {
            for (k, v) in [("Mode", "Constant"), ("NightTemperature", temp.as_str()), ("Active", active_str)] {
                let _ = Command::new("kwriteconfig6")
                    .args(["--notify", "--file", "kwinrc", "--group", "NightColor", "--key", k, v])
                    .status();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_valid_and_rejects_invalid_hhmm() {
        assert_eq!(parse_hhmm("00:00"), Some(0));
        assert_eq!(parse_hhmm("21:30"), Some(21 * 60 + 30));
        assert_eq!(parse_hhmm(" 07:05 "), Some(7 * 60 + 5));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("12:60"), None);
        assert_eq!(parse_hhmm("abc"), None);
    }

    #[test]
    fn window_handles_overnight_and_daytime_ranges() {
        // Overnight: 21:00 -> 07:00
        let (from, to) = (21 * 60, 7 * 60);
        assert!(in_window(21 * 60, from, to));
        assert!(in_window(23 * 60 + 59, from, to));
        assert!(in_window(0, from, to));
        assert!(in_window(6 * 60 + 59, from, to));
        assert!(!in_window(7 * 60, from, to));
        assert!(!in_window(12 * 60, from, to));
        assert!(!in_window(20 * 60 + 59, from, to));

        // Daytime: 09:00 -> 17:00
        let (from, to) = (9 * 60, 17 * 60);
        assert!(in_window(9 * 60, from, to));
        assert!(in_window(12 * 60, from, to));
        assert!(!in_window(17 * 60, from, to));
        assert!(!in_window(8 * 60 + 59, from, to));

        // Equal start and end: always active
        assert!(in_window(12 * 60, 10 * 60, 10 * 60));
    }

    #[test]
    fn extracts_schedule_from_snapshot() {
        let s = from_snapshot(&json!({
            "display": { "night": { "on": true, "mode": "custom", "temperature": 3800, "from": "22:15", "to": "06:45" } }
        }));
        assert!(s.on);
        assert!(s.custom);
        assert_eq!(s.temp, 3800);
        assert_eq!(s.from_min, 22 * 60 + 15);
        assert_eq!(s.to_min, 6 * 60 + 45);
    }
}
