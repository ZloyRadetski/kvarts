//! Settings the system keeps, not the profile: the time zone, network time, which application opens a kind of
//! file, the terminal. A field names one with `state = "…"`; Settings reads it from the system each time and a
//! change takes effect at once (no Save, no profile, no reset to a theme's value).
//!
//! `time.zone`, `time.ntp`, `time.synced` (read only), `time.set` (write only, "YYYY-MM-DD HH:MM[:SS]"),
//! `default:<type>[,<type>…]` (the first type is read, all are written), `terminal`.
use crate::desktop;
use serde_json::{json, Value as Json};
use std::process::{Command, Stdio};

fn timedatectl(args: &[&str]) -> Result<String, String> {
    let o = Command::new("timedatectl").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// `timedatectl show` once, as key → value
pub fn time_status() -> std::collections::HashMap<String, String> {
    timedatectl(&["show"]).unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// the zone `/etc/localtime` points to (when timedated does not answer)
fn zone_from_link() -> Option<String> {
    let t = std::fs::read_link("/etc/localtime").ok()?;
    let s = t.to_string_lossy();
    s.split_once("zoneinfo/").map(|(_, z)| z.to_string())
}

/// a zone name that exists in the zone database (no `..`, no absolute path)
pub fn zone_exists(z: &str) -> bool {
    !z.is_empty() && !z.contains("..") && !z.starts_with('/') && std::path::Path::new("/usr/share/zoneinfo").join(z).is_file()
}

/// the date a person typed, as timedatectl takes it: `2026-12-21 14:05[:00]`
pub fn parse_time(s: &str) -> Option<String> {
    let s = s.trim().replace('T', " ");
    let (d, t) = s.split_once(' ')?;
    let d: Vec<u32> = d.split(['-', '.']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let t: Vec<u32> = t.trim().split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    // 21.12.2026 as well as 2026-12-21
    let (y, m, day) = match d.as_slice() {
        [y, m, dd] if *y > 31 => (*y, *m, *dd),
        [dd, m, y] if *y > 31 => (*y, *m, *dd),
        _ => return None,
    };
    let (h, mi, sec) = match t.as_slice() {
        [h, mi] => (*h, *mi, 0),
        [h, mi, s] => (*h, *mi, *s),
        _ => return None,
    };
    (1970..=2200).contains(&y)
        .then_some(())
        .filter(|_| (1..=12).contains(&m) && (1..=31).contains(&day) && h < 24 && mi < 60 && sec < 60)
        .map(|_| format!("{y:04}-{m:02}-{day:02} {h:02}:{mi:02}:{sec:02}"))
}

pub fn get(state: &str, lang: &str) -> Option<Json> {
    match state {
        "time.zone" => time_status().remove("Timezone").filter(|z| !z.is_empty()).or_else(zone_from_link).map(Json::from),
        "time.ntp" => Some(json!(time_status().get("NTP").is_some_and(|v| v == "yes"))),
        "time.synced" => Some(json!(time_status().get("NTPSynchronized").is_some_and(|v| v == "yes"))),
        "terminal" => desktop::terminal(&desktop::applications(lang)).map(Json::from),
        s => {
            let mime = s.strip_prefix("default:")?.split(',').next()?;
            desktop::default_for(mime, &desktop::applications(lang)).map(Json::from)
        }
    }
}

/// Change it. May wait for a password (polkit): call it off the window's thread.
pub fn set(state: &str, v: &Json) -> Result<(), String> {
    let text = v.as_str().unwrap_or("");
    match state {
        "time.zone" if zone_exists(text) => timedatectl(&["set-timezone", text]).map(|_| ()),
        "time.zone" => Err(format!("unknown time zone {text}")),
        "time.ntp" => timedatectl(&["set-ntp", if v.as_bool().unwrap_or(false) { "true" } else { "false" }]).map(|_| ()),
        "time.set" => {
            let t = parse_time(text).ok_or_else(|| format!("not a date and time: {text}"))?;
            timedatectl(&["set-time", &t]).map(|_| ())
        }
        "terminal" if desktop::find(text).is_some() => desktop::set_terminal(text).map_err(|e| e.to_string()),
        s if s.starts_with("default:") && desktop::find(text).is_some() => {
            let mimes: Vec<&str> = s["default:".len()..].split(',').filter(|m| !m.is_empty()).collect();
            desktop::set_default(&mimes, text).map_err(|e| e.to_string())
        }
        _ => Err(format!("cannot set {state} to {text}")),
    }
}

/// Choices of a `default:` or `terminal` field: the applications able to do it (value = desktop id, label = name).
pub fn choices(state: &str, lang: &str) -> Vec<(String, String)> {
    let apps = desktop::applications(lang);
    let mut v: Vec<(String, String)> = if state == "terminal" {
        desktop::terminals(&apps).into_iter().map(|a| (a.id.clone(), a.name.clone())).collect()
    } else if let Some(mimes) = state.strip_prefix("default:") {
        let mimes: Vec<&str> = mimes.split(',').collect();
        apps.iter()
            .filter(|a| !a.hidden && a.installed() && a.mimes.iter().any(|m| mimes.contains(&m.as_str())))
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect()
    } else {
        vec![]
    };
    // two entries with one name (a Flatpak and a package): tell them apart
    let names: Vec<String> = v.iter().map(|(_, n)| n.clone()).collect();
    for (id, n) in v.iter_mut() {
        if names.iter().filter(|x| *x == n).count() > 1 {
            *n = format!("{n} ({})", id.trim_end_matches(".desktop"));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_dates_are_read_both_ways_round() {
        assert_eq!(parse_time("2026-12-21 14:05").as_deref(), Some("2026-12-21 14:05:00"));
        assert_eq!(parse_time("21.12.2026 9:05:07").as_deref(), Some("2026-12-21 09:05:07"));
        assert_eq!(parse_time("2026-13-01 10:00"), None);
        assert_eq!(parse_time("tomorrow"), None);
        assert!(!zone_exists("../etc/passwd") && !zone_exists("/etc/passwd"));
    }
}
