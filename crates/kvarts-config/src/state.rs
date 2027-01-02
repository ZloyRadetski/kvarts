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

/// valid RFC-1123 host name label (1..=63 ASCII letters, digits, hyphens; no leading/trailing hyphen)
pub fn valid_hostname(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.len() <= 63
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn hostnamectl(args: &[&str]) -> Result<String, String> {
    let o = Command::new("hostnamectl").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

fn run_out(cmd: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new("timeout").arg("5").arg(cmd).args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

// ---- audio (PipeWire: wpctl / pactl) --------------------------------------------------------

/// Parse `wpctl status` section ("Sinks" or "Sources") into `(id, name, is_default)`.
fn parse_wpctl_section(text: &str, section: &str) -> Vec<(String, String, bool)> {
    let mut inside = false;
    let mut res = vec![];
    for l in text.lines() {
        let t = l.trim_start_matches(|c: char| c == '│' || c == '├' || c == '└' || c == '─' || c.is_whitespace());
        if t.ends_with(':') && !t.starts_with(|c: char| c.is_ascii_digit() || c == '*') {
            inside = t.trim_end_matches(':') == section;
            continue;
        }
        if !inside {
            continue;
        }
        let is_def = t.starts_with('*');
        let t = t.trim_start_matches('*').trim();
        if let Some((id, rest)) = t.split_once('.') {
            let id = id.trim();
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                let name = rest.split('[').next().unwrap_or("").trim().to_string();
                res.push((id.to_string(), name, is_def));
            }
        }
    }
    res
}

/// Parse `wpctl get-volume @DEFAULT_AUDIO_*@` output: `"Volume: 0.65 [MUTED]"` -> `(65, true)`.
fn parse_wpctl_volume(text: &str) -> Option<(u32, bool)> {
    let rest = text.trim().strip_prefix("Volume:")?.trim();
    let num: f64 = rest.split_whitespace().next()?.parse().ok()?;
    let muted = rest.contains("[MUTED]");
    Some(((num * 100.0).round().clamp(0.0, 200.0) as u32, muted))
}

/// Parse left and right channel percentages from `pactl get-sink-volume @DEFAULT_SINK@`.
fn parse_pactl_lr(text: &str) -> Option<(u32, u32)> {
    let mut vals = vec![];
    for part in text.split('/') {
        let t = part.trim();
        if let Some(p) = t.strip_suffix('%') {
            if let Ok(n) = p.trim().parse::<u32>() {
                vals.push(n);
            }
        }
    }
    if vals.len() >= 2 { Some((vals[0], vals[1])) } else { None }
}

/// Convert `(left%, right%)` into balance in `-100..=100` (`-100` full left, `0` center, `+100` full right).
fn lr_to_balance(l: u32, r: u32) -> i32 {
    let max = l.max(r);
    if max == 0 {
        return 0;
    }
    if l >= r {
        -(((max - r) as f64 / max as f64) * 100.0).round() as i32
    } else {
        (((max - l) as f64 / max as f64) * 100.0).round() as i32
    }
}

/// Convert base volume `max_vol` and `balance` (`-100..=100`) into `(left%, right%)`.
fn balance_to_lr(max_vol: u32, balance: i32) -> (u32, u32) {
    let b = balance.clamp(-100, 100);
    if b < 0 {
        let r = ((max_vol as f64) * (100 + b) as f64 / 100.0).round() as u32;
        (max_vol, r)
    } else if b > 0 {
        let l = ((max_vol as f64) * (100 - b) as f64 / 100.0).round() as u32;
        (l, max_vol)
    } else {
        (max_vol, max_vol)
    }
}

/// Parse `pactl list cards`: `(card_name, active_profile, [(profile_id, label)])` for each card.
fn parse_pactl_cards(text: &str) -> Vec<(String, String, Vec<(String, String)>)> {
    let mut cards = vec![];
    let mut name = String::new();
    let mut active = String::new();
    let mut profiles: Vec<(String, String)> = vec![];
    let mut in_profiles = false;
    let flush = |cards: &mut Vec<_>, name: &mut String, active: &mut String, profiles: &mut Vec<(String, String)>| {
        if !name.is_empty() && !profiles.is_empty() {
            cards.push((std::mem::take(name), std::mem::take(active), std::mem::take(profiles)));
        } else {
            name.clear();
            active.clear();
            profiles.clear();
        }
    };
    for line in text.lines() {
        let t = line.trim();
        if line.starts_with("Card #") {
            flush(&mut cards, &mut name, &mut active, &mut profiles);
            in_profiles = false;
        } else if let Some(n) = t.strip_prefix("Name:") {
            name = n.trim().to_string();
        } else if t == "Profiles:" {
            in_profiles = true;
        } else if let Some(ap) = t.strip_prefix("Active Profile:") {
            in_profiles = false;
            active = ap.trim().to_string();
        } else if t == "Ports:" || t == "Properties:" {
            in_profiles = false;
        } else if in_profiles {
            if let Some((pid, desc)) = t.split_once(": ") {
                // strip trailing "(sinks: 1, sources: 0, priority: ..., available: yes)"
                let clean = desc.split(" (sinks:").next().unwrap_or(desc).trim();
                let available = !desc.contains("available: no");
                if available && pid != "off" {
                    profiles.push((pid.trim().to_string(), clean.to_string()));
                }
            }
        }
    }
    flush(&mut cards, &mut name, &mut active, &mut profiles);
    cards
}

fn active_audio_card() -> Option<(String, String, Vec<(String, String)>)> {
    let cards = parse_pactl_cards(&run_out("pactl", &["list", "cards"]).ok()?);
    if cards.is_empty() {
        return None;
    }
    // prefer the card matching the default sink's prefix (e.g. `alsa_card.pci-...` vs `alsa_output.pci-...` or `bluez_card.` vs `bluez_output.`)
    let def_sink = run_out("pactl", &["get-default-sink"]).unwrap_or_default();
    let suffix = def_sink.split_once('.').map(|(_, s)| s.split('.').next().unwrap_or("")).unwrap_or("");
    if !suffix.is_empty() {
        if let Some(c) = cards.iter().find(|(n, _, _)| n.contains(suffix)) {
            return Some(c.clone());
        }
    }
    cards.into_iter().next()
}

// ---- keyboard backlight & power hardware ----------------------------------------------------

fn kbd_backlight_dir() -> Option<std::path::PathBuf> {
    std::fs::read_dir("/sys/class/leds").ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.contains("kbd_backlight"))
    })
}

fn read_u32(p: &std::path::Path) -> Option<u32> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

fn kbd_backlight_get() -> Option<u32> {
    let dir = kbd_backlight_dir()?;
    let (now, max) = (read_u32(&dir.join("brightness"))?, read_u32(&dir.join("max_brightness"))?);
    (max > 0).then(|| (now * 100 + max / 2) / max)
}

fn kbd_backlight_set(percent: u32) -> Result<(), String> {
    let dir = kbd_backlight_dir().ok_or_else(|| "no keyboard backlight".to_string())?;
    let max = read_u32(&dir.join("max_brightness")).filter(|&m| m > 0).ok_or_else(|| "invalid max_brightness".to_string())?;
    let val = ((percent.min(100) as u64 * max as u64 + 50) / 100) as u32;
    let v_str = val.to_string();
    if run_out("busctl", &["call", "org.freedesktop.UPower", "/org/freedesktop/UPower/KbdBacklight", "org.freedesktop.UPower.KbdBacklight", "SetBrightness", "i", &v_str]).is_ok() {
        return Ok(());
    }
    let name = dir.file_name().and_then(|n| n.to_str()).ok_or_else(|| "bad led name".to_string())?;
    run_out("busctl", &["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "leds", name, &v_str]).map(|_| ())
}

fn parse_power_profiles(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim().trim_start_matches('*').trim();
        let Some(name) = t.strip_suffix(':') else { continue };
        let label = match name {
            "performance" => crate::i18n::tr("Performance"),
            "balanced" => crate::i18n::tr("Balanced"),
            "power-saver" => crate::i18n::tr("Power saver"),
            _ => continue,
        };
        out.push((name.to_string(), label));
    }
    out
}

fn charge_limit_path() -> Option<std::path::PathBuf> {
    std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().map(|e| e.path()).find_map(|p| {
        let name = p.file_name()?.to_str()?.to_string();
        if !name.starts_with("BAT") || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let thr = p.join("charge_control_end_threshold");
        thr.is_file().then_some(thr)
    })
}

pub fn get(state: &str, lang: &str) -> Option<Json> {
    match state {
        "time.zone" => time_status().remove("Timezone").filter(|z| !z.is_empty()).or_else(zone_from_link).map(Json::from),
        "time.ntp" => Some(json!(time_status().get("NTP").is_some_and(|v| v == "yes"))),
        "time.synced" => Some(json!(time_status().get("NTPSynchronized").is_some_and(|v| v == "yes"))),
        "time.local_rtc" => Some(json!(time_status().get("LocalRTC").is_some_and(|v| v == "yes"))),
        "about.host" => std::fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|s| Json::from(s.trim().to_string())),
        "keyboard.backlight" => kbd_backlight_get().map(Json::from),
        "sound.sink" => {
            let text = run_out("wpctl", &["status"]).ok()?;
            let list = parse_wpctl_section(&text, "Sinks");
            list.iter().find(|(_, _, d)| *d).or_else(|| list.first()).map(|(id, _, _)| Json::from(id.clone()))
        }
        "sound.source" => {
            let text = run_out("wpctl", &["status"]).ok()?;
            let list = parse_wpctl_section(&text, "Sources");
            list.iter().find(|(_, _, d)| *d).or_else(|| list.first()).map(|(id, _, _)| Json::from(id.clone()))
        }
        "sound.volume" => run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).ok().and_then(|t| parse_wpctl_volume(&t)).map(|(v, _)| Json::from(v)),
        "sound.mute" => run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).ok().and_then(|t| parse_wpctl_volume(&t)).map(|(_, m)| Json::from(m)),
        "sound.mic_volume" => run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]).ok().and_then(|t| parse_wpctl_volume(&t)).map(|(v, _)| Json::from(v)),
        "sound.mic_mute" => run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]).ok().and_then(|t| parse_wpctl_volume(&t)).map(|(_, m)| Json::from(m)),
        "sound.balance" => {
            let text = run_out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]).ok()?;
            let (l, r) = parse_pactl_lr(&text)?;
            Some(Json::from(lr_to_balance(l, r)))
        }
        "sound.profile" => {
            let (card, active, profiles) = active_audio_card()?;
            if profiles.len() < 2 { return None; }
            Some(Json::from(format!("{card}\t{active}")))
        }
        "power.profile" => {
            let p = run_out("powerprofilesctl", &["get"]).ok()?;
            (!p.is_empty()).then(|| Json::from(p))
        }
        "power.charge_limit" => {
            let p = charge_limit_path()?;
            read_u32(&p).map(Json::from)
        }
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
        "time.local_rtc" => timedatectl(&["set-local-rtc", if v.as_bool().unwrap_or(false) { "1" } else { "0" }, "--adjust-system-clock"]).map(|_| ()),
        "time.set" => {
            let t = parse_time(text).ok_or_else(|| format!("not a date and time: {text}"))?;
            timedatectl(&["set-time", &t]).map(|_| ())
        }
        "about.host" => {
            let name = text.trim();
            if !valid_hostname(name) {
                return Err(format!("invalid computer name: {name}"));
            }
            hostnamectl(&["set-hostname", name]).map(|_| ())
        }
        "keyboard.backlight" => kbd_backlight_set(v.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32),
        "sound.sink" if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) => run_out("wpctl", &["set-default", text]).map(|_| ()),
        "sound.source" if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) => run_out("wpctl", &["set-default", text]).map(|_| ()),
        "sound.volume" => {
            let pct = v.as_f64().unwrap_or(0.0).round().clamp(0.0, 150.0) as u32;
            let lim = if pct > 100 { "1.5" } else { "1.0" };
            let arg = format!("{pct}%");
            run_out("wpctl", &["set-volume", "-l", lim, "@DEFAULT_AUDIO_SINK@", &arg]).map(|_| ())
        }
        "sound.mute" => run_out("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", if v.as_bool().unwrap_or(false) { "1" } else { "0" }]).map(|_| ()),
        "sound.mic_volume" => {
            let pct = v.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32;
            let arg = format!("{pct}%");
            run_out("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SOURCE@", &arg]).map(|_| ())
        }
        "sound.mic_mute" => run_out("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", if v.as_bool().unwrap_or(false) { "1" } else { "0" }]).map(|_| ()),
        "sound.balance" => {
            let bal = v.as_f64().unwrap_or(0.0).round().clamp(-100.0, 100.0) as i32;
            let cur = run_out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]).ok().and_then(|t| parse_pactl_lr(&t)).map(|(l, r)| l.max(r)).unwrap_or(50);
            let (l, r) = balance_to_lr(cur, bal);
            run_out("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &format!("{l}%"), &format!("{r}%")]).map(|_| ())
        }
        "sound.profile" => {
            let (card, prof) = text.split_once('\t').ok_or_else(|| "invalid audio profile".to_string())?;
            run_out("pactl", &["set-card-profile", card, prof]).map(|_| ())
        }
        "power.profile" if matches!(text, "performance" | "balanced" | "power-saver") => {
            run_out("powerprofilesctl", &["set", text]).map(|_| ())
        }
        "power.charge_limit" => {
            let path = charge_limit_path().ok_or_else(|| "battery charge limit not supported".to_string())?;
            let pct = (v.as_f64().unwrap_or(80.0).round().clamp(50.0, 100.0) as u32).to_string();
            let path_str = path.to_string_lossy().into_owned();
            let o = Command::new("pkexec")
                .args(["sh", "-c", "printf '%s\n' \"$1\" > \"$2\"", "sh", &pct, &path_str])
                .stdin(Stdio::null())
                .output()
                .map_err(|e| e.to_string())?;
            if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
        }
        "terminal" if desktop::find(text).is_some() => desktop::set_terminal(text).map_err(|e| e.to_string()),
        s if s.starts_with("default:") && desktop::find(text).is_some() => {
            let mimes: Vec<&str> = s["default:".len()..].split(',').filter(|m| !m.is_empty()).collect();
            desktop::set_default(&mimes, text).map_err(|e| e.to_string())
        }
        _ => Err(format!("cannot set {state} to {text}")),
    }
}

/// Choices of a `default:`, `terminal`, `sound.*`, or `power.profile` field.
pub fn choices(state: &str, lang: &str) -> Vec<(String, String)> {
    match state {
        "sound.sink" => return run_out("wpctl", &["status"]).map(|t| parse_wpctl_section(&t, "Sinks").into_iter().map(|(id, name, _)| (id, name)).collect()).unwrap_or_default(),
        "sound.source" => return run_out("wpctl", &["status"]).map(|t| parse_wpctl_section(&t, "Sources").into_iter().map(|(id, name, _)| (id, name)).collect()).unwrap_or_default(),
        "sound.profile" => {
            return active_audio_card()
                .map(|(card, _, profiles)| profiles.into_iter().map(|(p, label)| (format!("{card}\t{p}"), label)).collect())
                .unwrap_or_default();
        }
        "power.profile" => return run_out("powerprofilesctl", &["list"]).map(|t| parse_power_profiles(&t)).unwrap_or_default(),
        _ => {}
    }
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
        assert!(valid_hostname("kvarts-pc"));
        assert!(valid_hostname("host01"));
        assert!(!valid_hostname("") && !valid_hostname("-bad") && !valid_hostname("bad-") && !valid_hostname("a b") && !valid_hostname("a.b"));
    }

    #[test]
    fn audio_and_power_parsers() {
        let wp = "Audio\n ├─ Sinks:\n │    44. Built-in Audio [vol: 0.50]\n │  * 52. Headphones [vol: 0.80]\n ├─ Sources:\n │  * 60. USB Mic [vol: 1.00]\n";
        assert_eq!(parse_wpctl_section(wp, "Sinks"), vec![("44".into(), "Built-in Audio".into(), false), ("52".into(), "Headphones".into(), true)]);
        assert_eq!(parse_wpctl_section(wp, "Sources"), vec![("60".into(), "USB Mic".into(), true)]);
        assert_eq!(parse_wpctl_volume("Volume: 0.72\n"), Some((72, false)));
        assert_eq!(parse_wpctl_volume("Volume: 1.25 [MUTED]\n"), Some((125, true)));

        let pv = "Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 65536 / 100% /   0.00 dB\n";
        assert_eq!(parse_pactl_lr(pv), Some((50, 100)));
        assert_eq!(lr_to_balance(50, 100), 50);
        assert_eq!(lr_to_balance(100, 100), 0);
        assert_eq!(lr_to_balance(100, 0), -100);
        assert_eq!(balance_to_lr(80, 0), (80, 80));
        assert_eq!(balance_to_lr(80, 50), (40, 80));
        assert_eq!(balance_to_lr(80, -100), (80, 0));

        let cards = "Card #1\n\tName: bluez_card.AA\n\tProfiles:\n\t\ta2dp-sink: High Fidelity Playback (A2DP Sink) (sinks: 1, sources: 0, priority: 40, available: yes)\n\t\theadset-head-unit: Headset Head Unit (HSP/HFP) (sinks: 1, sources: 1, priority: 10, available: yes)\n\t\toff: Off (sinks: 0, sources: 0, priority: 0, available: yes)\n\tActive Profile: a2dp-sink\n";
        let parsed = parse_pactl_cards(cards);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "bluez_card.AA");
        assert_eq!(parsed[0].1, "a2dp-sink");
        assert_eq!(parsed[0].2.len(), 2);

        let pp = "  performance:\n    CpuDriver: amd_pstate\n* balanced:\n    CpuDriver: amd_pstate\n  power-saver:\n    CpuDriver: amd_pstate\n";
        assert_eq!(parse_power_profiles(pp).iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), vec!["performance", "balanced", "power-saver"]);
    }
}
