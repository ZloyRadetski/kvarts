//! System-wide numbers for the Performance tab: CPU, memory and network, read from /proc and /sys; disks and
//! graphics cards are in `disks` and `gpu`.
use crate::{disks, gpu};
use std::fs;

#[derive(Debug, Clone, Default)]
pub struct Snap {
    pub cpu_total: u64,
    pub cpu_idle: u64,
    pub mem_total: u64,
    pub mem_avail: u64,
    pub cached: u64,
    pub swap_total: u64,
    pub swap_free: u64,
    pub mem_free: u64,
    /// `(bytes stored, bytes of memory they take)` over all zram devices
    pub zram: (u64, u64),
    /// `(cpu number, total, idle)` of every processor that is online
    pub per_cpu: Vec<(usize, u64, u64)>,
    pub cpu_temp: Option<f64>,
    pub nets: Vec<(String, u64, u64)>,
    pub uptime: f64,
    pub mhz: Option<f64>,
    pub disks: Vec<disks::Disk>,
}

/// one second of the system, as a share or a rate
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Point {
    pub cpu: f64,
    pub mem: f64,
    /// `(cpu number, load)` of every processor
    pub cores: Vec<(usize, f64)>,
    /// `(interface, received, sent)` in bytes per second
    pub nets: Vec<(String, f64, f64)>,
    pub disks: Vec<disks::Rate>,
    /// per card: load and video memory in use, both 0–100, then encoder and decoder
    pub gpus: Vec<[f64; 4]>,
}

/// what does not change while the window is open
#[derive(Debug, Clone, Default)]
pub struct Static {
    pub cpu_model: String,
    pub threads: usize,
    pub cores: usize,
    /// the processors of the performance and the efficiency cores; both empty unless the CPU is hybrid
    pub p_cpus: Vec<usize>,
    pub e_cpus: Vec<usize>,
}

/// `0-3,8` as the kernel writes a set of processors
pub fn parse_cpu_list(text: &str) -> Vec<usize> {
    text.trim()
        .split(',')
        .filter_map(|r| {
            let (a, b) = r.split_once('-').unwrap_or((r, r));
            Some(a.parse().ok()?..=b.parse().ok()?)
        })
        .flatten()
        .collect()
}

/// `(cpu number, total, idle)` of the per-processor lines
pub fn parse_cpus(text: &str) -> Vec<(usize, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let (n, rest) = l.strip_prefix("cpu")?.split_once(' ')?;
            let (total, idle) = parse_cpu(&format!("cpu {rest}"))?;
            Some((n.parse().ok()?, total, idle))
        })
        .collect()
}

/// `(total, idle)` jiffies of the first line (all CPUs); guest time is already inside user time
pub fn parse_cpu(text: &str) -> Option<(u64, u64)> {
    let rest = text.lines().next()?.strip_prefix("cpu")?;
    let v: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() < 5 {
        return None;
    }
    Some((v.iter().take(8).sum(), v[3] + v[4]))
}

/// `(total, available, cached, swap total, swap free, free)` in bytes
pub fn parse_mem(text: &str) -> Option<(u64, u64, u64, u64, u64, u64)> {
    let kb = |key: &str| text.lines().find_map(|l| l.strip_prefix(key))?.split_whitespace().next()?.parse::<u64>().ok();
    Some((kb("MemTotal:")? * 1024, kb("MemAvailable:")? * 1024, kb("Cached:").unwrap_or(0) * 1024, kb("SwapTotal:").unwrap_or(0) * 1024, kb("SwapFree:").unwrap_or(0) * 1024, kb("MemFree:").unwrap_or(0) * 1024))
}

/// `(name, bytes received, bytes sent)` per interface, without loopback
pub fn parse_net(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .skip(2)
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let name = name.trim();
            if name == "lo" {
                return None;
            }
            let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            Some((name.to_string(), *f.first()?, *f.get(8)?))
        })
        .collect()
}

/// Only real network hardware is counted: what a tunnel or a bridge carries passes through it too, and would
/// be counted twice. With no hardware to be seen (a container) everything stays.
pub fn physical_only(nets: Vec<(String, u64, u64)>, is_hw: &dyn Fn(&str) -> bool) -> Vec<(String, u64, u64)> {
    if nets.iter().any(|n| is_hw(&n.0)) { nets.into_iter().filter(|n| is_hw(&n.0)).collect() } else { nets }
}

pub fn parse_static(text: &str) -> Static {
    let model = text.lines().find_map(|l| l.strip_prefix("model name")).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    let threads = text.lines().filter(|l| l.starts_with("processor")).count();
    // a core is a (package, core id) pair; threads of one core share it
    let (mut pkg, mut cores) = (String::new(), std::collections::HashSet::new());
    for l in text.lines() {
        let val = || l.split_once(':').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
        if l.starts_with("physical id") {
            pkg = val();
        } else if l.starts_with("core id") {
            cores.insert((pkg.clone(), val()));
        }
    }
    Static { cpu_model: model, threads, cores: if cores.is_empty() { threads } else { cores.len() }, ..Default::default() }
}

fn mhz_now() -> Option<f64> {
    let mut v = vec![];
    for e in fs::read_dir("/sys/devices/system/cpu").ok()?.flatten() {
        if let Ok(k) = fs::read_to_string(e.path().join("cpufreq/scaling_cur_freq"))
            && let Ok(k) = k.trim().parse::<f64>()
        {
            v.push(k / 1000.0);
        }
    }
    if v.is_empty() {
        let t = fs::read_to_string("/proc/cpuinfo").ok()?;
        v = t.lines().filter_map(|l| l.strip_prefix("cpu MHz")?.split_once(':')?.1.trim().parse().ok()).collect();
    }
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// the package temperature, from the sensor driver of Intel or AMD processors
fn cpu_temp() -> Option<f64> {
    fs::read_dir("/sys/class/hwmon").ok()?.flatten().find_map(|e| {
        let name = fs::read_to_string(e.path().join("name")).ok()?;
        if !matches!(name.trim(), "coretemp" | "k10temp" | "zenpower") {
            return None;
        }
        Some(fs::read_to_string(e.path().join("temp1_input")).ok()?.trim().parse::<f64>().ok()? / 1000.0)
    })
}

/// `mm_stat` of a zram device: `(bytes stored, bytes of memory used for them)`
pub fn parse_zram(text: &str) -> Option<(u64, u64)> {
    let v: Vec<u64> = text.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    Some((*v.first()?, *v.get(2)?))
}

fn zram() -> (u64, u64) {
    let Ok(dir) = fs::read_dir("/sys/block") else { return (0, 0) };
    dir.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("zram"))
        .filter_map(|e| parse_zram(&fs::read_to_string(e.path().join("mm_stat")).ok()?))
        .fold((0, 0), |a, z| (a.0 + z.0, a.1 + z.1))
}

pub fn read() -> Snap {
    let r = |p: &str| fs::read_to_string(p).unwrap_or_default();
    let stat = r("/proc/stat");
    let (cpu_total, cpu_idle) = parse_cpu(&stat).unwrap_or((0, 0));
    let (mem_total, mem_avail, cached, swap_total, swap_free, mem_free) = parse_mem(&r("/proc/meminfo")).unwrap_or_default();
    Snap {
        cpu_total,
        cpu_idle,
        mem_total,
        mem_avail,
        cached,
        swap_total,
        swap_free,
        mem_free,
        zram: zram(),
        per_cpu: parse_cpus(&stat),
        cpu_temp: cpu_temp(),
        nets: physical_only(parse_net(&r("/proc/net/dev")), &|n| std::path::Path::new("/sys/class/net").join(n).join("device").exists()),
        uptime: r("/proc/uptime").split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
        mhz: mhz_now(),
        disks: disks::read_all(),
    }
}

pub fn read_static() -> Static {
    let mut s = parse_static(&fs::read_to_string("/proc/cpuinfo").unwrap_or_default());
    let list = |p: &str| parse_cpu_list(&fs::read_to_string(p).unwrap_or_default());
    let (p, e) = (list("/sys/devices/cpu_core/cpus"), list("/sys/devices/cpu_atom/cpus"));
    if !p.is_empty() && !e.is_empty() {
        (s.p_cpus, s.e_cpus) = (p, e);
    }
    s
}

/// the rates between two snapshots `dt` seconds apart
pub fn point(prev: &Snap, cur: &Snap, gpus: &[gpu::Gpu], dt: f64) -> Point {
    let dt = dt.max(0.001);
    let load = |total: (u64, u64), idle: (u64, u64)| {
        let dtotal = total.1.saturating_sub(total.0) as f64;
        let didle = idle.1.saturating_sub(idle.0) as f64;
        if dtotal > 0.0 { ((dtotal - didle) / dtotal * 100.0).clamp(0.0, 100.0) } else { 0.0 }
    };
    Point {
        cpu: load((prev.cpu_total, cur.cpu_total), (prev.cpu_idle, cur.cpu_idle)),
        cores: cur.per_cpu.iter().map(|c| (c.0, prev.per_cpu.iter().find(|p| p.0 == c.0).map(|p| load((p.1, c.1), (p.2, c.2))).unwrap_or(0.0))).collect(),
        mem: if cur.mem_total > 0 { (cur.mem_total - cur.mem_avail.min(cur.mem_total)) as f64 / cur.mem_total as f64 * 100.0 } else { 0.0 },
        nets: cur.nets.iter().map(|n| {
            let was = prev.nets.iter().find(|p| p.0 == n.0).unwrap_or(n);
            (n.0.clone(), n.1.saturating_sub(was.1) as f64 / dt, n.2.saturating_sub(was.2) as f64 / dt)
        }).collect(),
        // a disk plugged in just now has no rate yet
        disks: cur.disks.iter().map(|d| disks::rate(&d.dev, &prev.disks.iter().find(|p| p.dev == d.dev).map(|p| p.now).unwrap_or(d.now), &d.now, dt)).collect(),
        gpus: gpus.iter().map(|g| {
            let mem = if g.mem_total > 0 { g.mem_used as f64 / g.mem_total as f64 * 100.0 } else { 0.0 };
            [g.usage.unwrap_or(0) as f64, mem, g.encoder.unwrap_or(0) as f64, g.decoder.unwrap_or(0) as f64]
        }).collect(),
    }
}

/// a round ceiling for a graph axis: 1, 2 or 5 times a power of ten, never below `floor`
pub fn nice_max(peak: f64, floor: f64) -> f64 {
    let v = peak.max(floor);
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * p).find(|c| *c >= v).unwrap_or(10.0 * p)
}

/// SVG path of a line through `vals` (0..=max) on a `w`×`h` canvas; newest value at the right edge,
/// `slots` is how many samples the canvas holds. `close` makes a filled area.
pub fn path(vals: &[f64], max: f64, slots: usize, w: f64, h: f64, close: bool) -> String {
    if vals.is_empty() || max <= 0.0 {
        return String::new();
    }
    let step = w / (slots.max(2) - 1) as f64;
    let x0 = w - step * (vals.len() - 1) as f64;
    let pt = |i: usize, v: f64| format!("{:.1} {:.1}", x0 + step * i as f64, h - 1.0 - (v / max).clamp(0.0, 1.0) * (h - 2.0));
    let mut s = String::new();
    for (i, v) in vals.iter().enumerate() {
        s += &format!("{} {} ", if i == 0 { "M" } else { "L" }, pt(i, *v));
    }
    if close {
        s += &format!("L {:.1} {h:.0} L {x0:.1} {h:.0} Z", w);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_line() {
        assert_eq!(parse_cpu("cpu  10 2 3 100 5 1 1 0 9 9\ncpu0 1"), Some((122, 105)));
        assert_eq!(parse_cpu("cpu 1 2"), None);
    }

    #[test]
    fn meminfo() {
        let t = "MemTotal: 1000 kB\nMemAvailable: 400 kB\nCached: 100 kB\nSwapTotal: 50 kB\nSwapFree: 20 kB\n";
        assert_eq!(parse_mem(t), Some((1000 * 1024, 400 * 1024, 100 * 1024, 50 * 1024, 20 * 1024, 0)));
    }

    #[test]
    fn net_dev_skips_loopback() {
        let t = "Inter-|   Receive\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets\n    lo: 5 0 0 0 0 0 0 0 5 0\n  eth0: 1000 1 0 0 0 0 0 0 2000 1 0\n";
        assert_eq!(parse_net(t), vec![("eth0".to_string(), 1000, 2000)]);
    }

    #[test]
    fn cpuinfo_counts_cores_not_threads() {
        let one = |c: u32| format!("processor : {c}\nmodel name\t: Test CPU @ 3GHz\nphysical id\t: 0\ncore id\t\t: {}\n", c / 2);
        let t: String = (0..4).map(one).collect();
        let s = parse_static(&t);
        assert_eq!((s.threads, s.cores, s.cpu_model.as_str()), (4, 2, "Test CPU @ 3GHz"));
    }

    #[test]
    fn rates_between_snapshots() {
        let a = Snap { cpu_total: 1000, cpu_idle: 800, mem_total: 1000, mem_avail: 250, nets: vec![("e".into(), 0, 0)], ..Default::default() };
        let b = Snap { cpu_total: 1200, cpu_idle: 900, nets: vec![("e".into(), 3000, 1000)], mem_total: 1000, mem_avail: 250, ..a.clone() };
        let p = point(&a, &b, &[], 2.0);
        assert_eq!((p.cpu, p.mem, p.nets), (50.0, 75.0, vec![("e".to_string(), 1500.0, 500.0)]));
    }

    #[test]
    fn processors_one_by_one() {
        assert_eq!(parse_cpu_list("0-2,5\n"), vec![0, 1, 2, 5]);
        assert_eq!(parse_cpu_list(""), Vec::<usize>::new());
        let t = "cpu  9 9 9 9 9\ncpu0 10 0 0 90 0\ncpu11 5 0 0 5 0\nintr 1 2";
        assert_eq!(parse_cpus(t), vec![(0, 100, 90), (11, 10, 5)]);
        assert_eq!(parse_zram("3272704   740764  1622016 0"), Some((3272704, 1622016)));
    }

    #[test]
    fn a_tunnel_is_not_counted_twice() {
        let nets = vec![("enp4s0".to_string(), 100, 10), ("tun0".to_string(), 90, 9)];
        assert_eq!(physical_only(nets.clone(), &|n| n == "enp4s0"), nets[..1]);
        assert_eq!(physical_only(nets.clone(), &|_| false), nets);
    }

    #[test]
    fn axis_is_round() {
        assert_eq!(nice_max(0.0, 1e5), 1e5);
        assert_eq!(nice_max(3.2e6, 1e5), 5e6);
        assert_eq!(nice_max(5e6, 1e5), 5e6);
        assert_eq!(nice_max(5.1e6, 1e5), 1e7);
    }

    #[test]
    fn path_runs_to_the_right_edge() {
        assert_eq!(path(&[], 1.0, 60, 600.0, 200.0, false), "");
        let p = path(&[0.0, 10.0], 10.0, 3, 100.0, 50.0, true);
        assert!(p.starts_with("M 50.0 49.0 L 100.0 1.0 L 100.0"), "{p}");
        assert!(p.ends_with('Z'));
    }
}
