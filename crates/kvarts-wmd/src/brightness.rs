//! Screen brightness: a laptop panel through logind, an external monitor through DDC/CI (`ddcutil`),
//! a screen in HDR mode through the compositor (such a monitor ignores DDC).
//!
//! DDC is slow and, on NVIDIA, freezes drawing while it runs (a menu opening then took 0.8 s), so
//! monitors are asked only when the set of screens changes; otherwise the last values are shown.
//!
//! At login that freeze held every program that was just creating its graphics context (the panel drew its first
//! frame after 1.35 s instead of 0.27 s), so the answers are kept on disk and nobody is asked in the first seconds.
//!
//! One worker does everything in turn: two DDC transactions on the same bus at once fail, and a single
//! one takes long enough that the positions a dragged slider sends meanwhile are collapsed to the last.

use kvarts_proto::{Backlight, Event};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}, time::{Duration, Instant}};
use tokio::{process::Command, sync::broadcast, sync::mpsc};

pub enum Request {
    Read,
    Set(String, u32),
}

const BACKLIGHT: &str = "/sys/class/backlight";
/// no monitor is asked for so long after the start: the desktop and the programs of the session are coming up
const QUIET: Duration = Duration::from_secs(25);

pub fn start(events: broadcast::Sender<Event>) -> mpsc::UnboundedSender<Request> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    kvarts_ipc::alive::essential("brightness", async move {
        let mut known: Vec<Backlight> = Vec::new();
        let started = Instant::now();
        let mut ddc = Ddc::load();
        let mut later = false;      // the question put off by QUIET is on its way
        let mut unsaved = false;
        let mut last_set: Option<Instant> = None;
        loop {
            let first = if unsaved || later {
                // the hand has left the slider: one write to the disk, not one for every step
                let wait = if unsaved { Duration::from_secs(2) } else { QUIET.saturating_sub(started.elapsed()) };
                match tokio::time::timeout(wait, rx.recv()).await {
                    Ok(r) => r,
                    Err(_) if unsaved => { ddc.save(); unsaved = false; continue }
                    Err(_) => { later = false; Some(Request::Read) }
                }
            } else { rx.recv().await };
            let Some(first) = first else { break };
            let (mut read_again, mut sets) = (false, BTreeMap::new());
            let mut next = Some(first);
            // Starting ddcutil for a write takes 0.3-0.7 s and stalls drawing (the direct bus write below is 20 ms), so while the hand is
            // moving the values go to the shell at once, and the monitors get the last one when the hand
            // stops for 100 ms (or every 300 ms of a long turn): a bus write is cheap, but monitors are slow.
            let began = Instant::now();
            loop {
                while let Some(r) = next {
                    match r {
                        Request::Read => read_again = true,
                        Request::Set(id, p) => {
                            // only screens we found ourselves: the id comes from a socket client
                            if let Some(d) = known.iter_mut().find(|d| d.id == id) {
                                let p = p.clamp(1, 100);
                                d.percent = p;
                                sets.insert(id, p);
                            }
                        }
                    }
                    next = rx.try_recv().ok();
                }
                if sets.is_empty() { break }
                // what the hand shows goes out at once, so the popup follows it smoothly
                let _ = events.send(Event::Brightness { displays: known.clone() });
                let left = Duration::from_millis(300).saturating_sub(began.elapsed());
                let wait = Duration::from_millis(100).min(left);
                if wait.is_zero() { break }
                match tokio::time::timeout(wait, rx.recv()).await {
                    Ok(Some(r)) => next = Some(r),
                    _ => break,
                }
            }
            // the screens are written at the same time (each has its own bus); the read-back is skipped
            // while the hand is still moving, since it doubles the traffic that makes drawing stutter
            let quick = last_set.is_some_and(|t: Instant| t.elapsed() < Duration::from_millis(800));
            if !sets.is_empty() { last_set = Some(Instant::now()) }
            // after a reboot a bus may belong to another monitor: ask before the first write
            if !ddc.sure && sets.keys().any(|id| id.starts_with("ddc:")) {
                known = read(&mut ddc, true).await;
                sets.retain(|id, _| known.iter().any(|d| d.id == *id));
                later = false;
            }
            let mut refused = false;
            let mut jobs = tokio::task::JoinSet::new();
            for (id, percent) in sets {
                jobs.spawn(async move { (id.clone(), percent, write(&id, percent, !quick).await) });
            }
            while let Some(Ok((id, percent, ok))) = jobs.join_next().await {
                if ok {
                    ddc.set(&id, percent);
                    unsaved = true;
                } else {
                    // a screen that refuses keeps its value: the slider has to go back to it
                    ddc.screens = None;
                    read_again = true;
                    refused = true;
                }
            }
            if read_again {
                // what was found before is shown while the screens are asked again
                if !known.is_empty() { let _ = events.send(Event::Brightness { displays: known.clone() }); }
                let quiet = started.elapsed() < QUIET && !refused;
                known = read(&mut ddc, !quiet).await;
                later = quiet && !ddc.sure;
                let _ = events.send(Event::Brightness { displays: known.clone() });
            }
        }
    });
    tx
}

/// what the monitors said when they were last asked
#[derive(Default, Serialize, Deserialize)]
struct Ddc {
    /// the screens that were there then; `None` = ask again
    screens: Option<Vec<String>>,
    found: Vec<Backlight>,
    /// the boot they were asked in: bus numbers may be others after the next one
    boot: String,
    /// asked in this boot, about the screens that are there now
    #[serde(skip)]
    sure: bool,
    /// a monitor did not answer: when, and with which screens. Asking takes seconds, so not at every look
    #[serde(skip)]
    failed: Option<(std::time::Instant, Vec<String>)>,
}

fn file() -> PathBuf { crate::reopen::state_dir().join("brightness.json") }
fn boot() -> String { std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().to_string() }

impl Ddc {
    fn load() -> Ddc {
        std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn save(&self) {
        let f = file();
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let Ok(text) = serde_json::to_string(self) else { return };
        if std::fs::read_to_string(&f).is_ok_and(|old| old == text) { return }
        if let Err(e) = kvarts_config::store::write_atomic(&f, &text) { eprintln!("kvarts-wmd: brightness is not remembered: {e:#}"); }
    }
    /// what is known fits the screens that are there: nobody has to be asked
    fn fits(&mut self, screens: &[String], boot: &str) -> bool {
        self.sure = self.screens.as_deref() == Some(screens) && self.boot == boot;
        self.sure
    }
    fn set(&mut self, id: &str, percent: u32) {
        if let Some(d) = self.found.iter_mut().find(|d| d.id == id) { d.percent = percent; }
    }
}

async fn ddcutil(args: &[&str]) -> Option<String> {
    let run = Command::new("ddcutil").args(args).kill_on_drop(true).output();
    let out = tokio::time::timeout(Duration::from_secs(8), run).await.ok()?.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sys_value(dir: &Path, file: &str) -> Option<u32> {
    std::fs::read_to_string(dir.join(file)).ok()?.trim().parse().ok()
}

/// `ask` = the monitors may be asked now; without it the remembered values stand for the same screens
async fn read(ddc: &mut Ddc, ask: bool) -> Vec<Backlight> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(BACKLIGHT).into_iter().flatten().flatten() {
        let (Some(now), Some(max)) = (sys_value(&e.path(), "brightness"), sys_value(&e.path(), "max_brightness")) else { continue };
        if max == 0 { continue }
        let name = e.file_name().to_string_lossy().into_owned();
        out.push(Backlight { id: format!("sys:{name}"), name: String::new(), percent: (now * 100 + max / 2) / max });
    }
    let (mut hdr, mut screens) = (Vec::new(), Vec::new());
    for o in crate::outputs::read().await {
        screens.push(format!("{} {} {} {:?}", o.name, o.title, o.enabled, o.picture.hdr));
        if let (true, Some(true), Some(percent)) = (o.enabled, o.picture.hdr, o.picture.brightness) {
            out.push(Backlight { id: format!("kms:{}", o.name), name: format!("{} · {}", o.name, o.title), percent });
            hdr.push(o.name);
        }
    }
    screens.sort();
    let boot = boot();
    let lately = ddc.failed.as_ref().is_some_and(|(at, s)| at.elapsed() < Duration::from_secs(30) && *s == screens);
    if !ddc.fits(&screens, &boot) && !lately {
        if ask {
            let (found, complete) = ask_monitors(&hdr).await;
            let failed = (!complete).then(|| (std::time::Instant::now(), screens.clone()));
            *ddc = Ddc { found, screens: complete.then_some(screens), boot, sure: complete, failed };
            ddc.save();
        } else if ddc.screens.as_ref() != Some(&screens) {
            return out;
        }
    }
    out.extend(ddc.found.iter().cloned());
    out
}

/// the monitors that answer over DDC, and whether all of those detected did
async fn ask_monitors(hdr: &[String]) -> (Vec<Backlight>, bool) {
    let (mut out, mut complete) = (Vec::new(), true);
    let Some(found) = ddcutil(&["detect", "--brief"]).await else { return (out, false) };
    for (bus, name) in parse_detect(&found) {
        // the name starts with the connector
        if hdr.iter().any(|c| name.split(" · ").next() == Some(c)) { continue }
        // feature 0x10 is luminance; a monitor without it is left out
        match ddcutil(&["--bus", &bus, "getvcp", "10", "--brief"]).await.and_then(|s| parse_vcp(&s)) {
            Some(percent) => out.push(Backlight { id: format!("ddc:{bus}"), name, percent }),
            None => complete = false,
        }
    }
    (out, complete)
}

/// (I2C bus, name) of each monitor in `ddcutil detect --brief`; "Invalid display" blocks are skipped
fn parse_detect(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for block in text.split("\n\n").filter(|b| b.starts_with("Display ")) {
        let field = |key: &str| block.lines().find_map(|l| l.trim().strip_prefix(key)).map(str::trim);
        let Some(bus) = field("I2C bus:").and_then(|b| b.strip_prefix("/dev/i2c-")) else { continue };
        let connector = field("DRM connector:").or_else(|| field("DRM_connector:")).map(|c| c.split_once('-').map_or(c, |x| x.1));
        let model = field("Monitor:").and_then(|m| m.split(':').nth(1)).filter(|m| !m.is_empty());
        let name = [connector, model].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        out.push((bus.to_string(), name));
    }
    out
}

/// "VCP 10 C <current> <max>"
fn parse_vcp(text: &str) -> Option<u32> {
    let mut w = text.split_whitespace().skip(3);
    let (now, max): (u32, u32) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
    (max > 0).then(|| (now * 100 + max / 2) / max)
}

/// VCP feature 0x10 (brightness) set over /dev/i2c-N: a DDC/CI "set" packet to the monitor at 0x37
fn ddc_set(bus: &str, percent: u32) -> bool {
    use std::{io::Write, os::fd::AsRawFd};
    let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(format!("/dev/i2c-{bus}")) else { return false };
    // I2C_SLAVE
    if unsafe { libc::ioctl(f.as_raw_fd(), 0x0703, 0x37) } < 0 { return false }
    let mut pkt = vec![0x51u8, 0x84, 0x03, 0x10, 0, percent.min(100) as u8];
    let sum = pkt.iter().fold(0x6eu8, |a, b| a ^ b);
    pkt.push(sum);
    f.write_all(&pkt).is_ok()
}

/// output and backlight names end up in an argument or a path: plain names only
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

async fn write(id: &str, percent: u32, verify: bool) -> bool {
    if let Some(output) = id.strip_prefix("kms:") {
        if !plain(output) { return false }
        return crate::outputs::set_brightness(output, percent).await;
    }
    if let Some(bus) = id.strip_prefix("ddc:") {
        let Ok(n) = bus.parse::<u32>() else { return false };
        let bus = n.to_string();
        let bus = bus.as_str();
        // monitors count 0..100 for this feature
        // ddcutil reads the value back: some picture modes take the command and ignore it
        // The DDC/CI packet is written straight to the bus: 20 ms, where starting ddcutil takes 0.4-0.7 s
        // and stalls drawing. ddcutil stays as the way out when the bus cannot be opened.
        let b = bus.to_string();
        if tokio::task::spawn_blocking(move || ddc_set(&b, percent)).await.is_ok_and(|r| r) { return true }
        let p = percent.to_string();
        let args: Vec<&str> = if verify { vec!["--bus", bus, "setvcp", "10", &p] } else { vec!["--bus", bus, "--noverify", "setvcp", "10", &p] };
        return ddcutil(&args).await.is_some();
    }
    let Some(name) = id.strip_prefix("sys:") else { return false };
    if !plain(name) { return false }
    let Some(max) = sys_value(&Path::new(BACKLIGHT).join(name), "max_brightness") else { return false };
    let value = (max as u64 * percent as u64 / 100).max(1) as u32;
    let Ok(conn) = zbus::Connection::system().await else { return false };
    conn.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1/session/auto", Some("org.freedesktop.login1.Session"),
        "SetBrightness", &("backlight", name, value)).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_values_need_the_same_screens_and_boot() {
        let screens = vec!["DP-1".to_string()];
        let mut d = Ddc { screens: Some(screens.clone()), boot: "a".into(), ..Default::default() };
        assert!(d.fits(&screens, "a") && d.sure);
        assert!(!d.fits(&screens, "b") && !d.sure);
        assert!(!d.fits(&["DP-2".to_string()], "a"));
        assert!(!Ddc::default().fits(&screens, "a"));
    }

    #[test]
    fn ddcutil_output() {
        let detect = "Display 1\n   I2C bus:          /dev/i2c-3\n   DRM connector:    card1-DP-1\n   Monitor:          AUS:VG27AQ5A:T5\n\nInvalid display\n   I2C bus:          /dev/i2c-9\n\nDisplay 2\n   I2C bus:          /dev/i2c-4\n";
        assert_eq!(parse_detect(detect), [("3".to_string(), "DP-1 · VG27AQ5A".to_string()), ("4".to_string(), String::new())]);
        assert_eq!(parse_vcp("VCP 10 C 80 100\n"), Some(80));
        assert_eq!(parse_vcp("VCP 10 ERR\n"), None);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn vcp_rounds_to_percent() {
        assert_eq!(parse_vcp("VCP 10 C 50 100"), Some(50));
        assert_eq!(parse_vcp("VCP 10 C 1 3"), Some(33));
        assert_eq!(parse_vcp("VCP 10 C 2 3"), Some(67));
        assert_eq!(parse_vcp("VCP 10 C 0 100"), Some(0));
        assert_eq!(parse_vcp("VCP 10 C 100 100"), Some(100));
        assert_eq!(parse_vcp("VCP 10 C 255 255"), Some(100));
    }

    #[test]
    fn vcp_bad_input() {
        assert_eq!(parse_vcp(""), None);
        assert_eq!(parse_vcp("VCP 10 C 5"), None);
        assert_eq!(parse_vcp("VCP 10 C x y"), None);
        assert_eq!(parse_vcp("VCP 10 C 5 0"), None);
        assert_eq!(parse_vcp("VCP 10 C -1 100"), None);
    }

    #[test]
    fn detect_empty_and_invalid() {
        assert!(parse_detect("").is_empty());
        assert!(parse_detect("Invalid display\n   I2C bus: /dev/i2c-9\n").is_empty());
        assert!(parse_detect("No displays found.\n").is_empty());
    }

    #[test]
    fn detect_name_variants() {
        let t = "Display 1\n   I2C bus:  /dev/i2c-5\n   DRM_connector: card0-HDMI-A-1\n   Monitor: DEL:DELL U2720Q:ABC\n";
        assert_eq!(parse_detect(t), [("5".to_string(), "HDMI-A-1 · DELL U2720Q".to_string())]);
        // connector without a card prefix dash stays whole; empty model dropped
        let t = "Display 1\n   I2C bus:  /dev/i2c-6\n   DRM connector: eDP\n   Monitor: AUS::X\n";
        assert_eq!(parse_detect(t), [("6".to_string(), "eDP".to_string())]);
    }

    #[test]
    fn detect_display_without_bus_is_skipped() {
        let t = "Display 1\n   DRM connector: card0-DP-1\n\nDisplay 2\n   I2C bus: /dev/i2c-2\n";
        assert_eq!(parse_detect(t).len(), 1);
        assert_eq!(parse_detect(t)[0].0, "2");
    }

    #[test]
    fn detect_bus_must_be_dev_i2c() {
        let t = "Display 1\n   I2C bus: /tmp/evil\n";
        assert!(parse_detect(t).is_empty());
    }

    #[test]
    fn plain_names() {
        assert!(plain("intel_backlight"));
        assert!(plain("DP-1"));
        assert!(!plain(""));
        assert!(!plain("a/b"));
        assert!(!plain(".."));
        assert!(!plain("a b"));
        assert!(!plain(&"a".repeat(65)));
        assert!(plain(&"a".repeat(64)));
    }

    #[test]
    fn sys_value_reads_numbers() {
        let d = std::env::temp_dir().join(format!("kvarts-wmd-bl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("max_brightness"), "96000\n").unwrap();
        std::fs::write(d.join("bad"), "abc").unwrap();
        assert_eq!(sys_value(&d, "max_brightness"), Some(96000));
        assert_eq!(sys_value(&d, "bad"), None);
        assert_eq!(sys_value(&d, "missing"), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[tokio::test]
    async fn write_rejects_bad_ids_without_side_effects() {
        for id in ["", "foo", "kms:", "kms:a b", "kms:../x", "ddc:abc", "ddc:", "ddc:-1", "sys:", "sys:../x", "sys:a/b"] {
            assert!(!write(id, 50, false).await, "{id:?}");
        }
    }
}
