//! Physical disks, each on its own: counters from /proc/diskstats, what they are from /sys, what is on them
//! from the udev database and the mount table. Nothing here touches the disk itself, so a sleeping HDD sleeps on.
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Counters {
    pub reads: u64,
    pub writes: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    /// milliseconds spent on reads and writes together
    pub wait_ms: u64,
    /// milliseconds the disk was busy
    pub io_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Part {
    pub name: String,
    pub size: u64,
    pub fs: String,
    pub label: String,
    pub mounts: Vec<String>,
    pub swap: bool,
    /// `(used, total)` of the mounted file system
    pub usage: Option<(u64, u64)>,
}

#[derive(Debug, Clone, Default)]
pub struct Disk {
    pub dev: String,
    pub model: String,
    /// NVMe, SSD, HDD or USB
    pub kind: &'static str,
    pub size: u64,
    pub temp: Option<f64>,
    pub parts: Vec<Part>,
    pub now: Counters,
}

/// one second of one disk
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rate {
    pub dev: String,
    pub read: f64,
    pub write: f64,
    /// share of time busy, 0–100
    pub busy: f64,
    /// average time of one request, ms
    pub wait: f64,
}

pub fn parse_diskstats(text: &str) -> HashMap<String, Counters> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 13 {
                return None;
            }
            let n = |i: usize| f[i].parse::<u64>().unwrap_or(0);
            let c = Counters { reads: n(3), writes: n(7), read_bytes: n(5) * 512, write_bytes: n(9) * 512, wait_ms: n(6) + n(10), io_ms: n(12) };
            Some((f[2].to_string(), c))
        })
        .collect()
}

pub fn rate(dev: &str, a: &Counters, b: &Counters, dt: f64) -> Rate {
    let dt = dt.max(0.001);
    let d = |x: u64, y: u64| y.saturating_sub(x) as f64;
    let ios = d(a.reads, b.reads) + d(a.writes, b.writes);
    Rate {
        dev: dev.to_string(),
        read: d(a.read_bytes, b.read_bytes) / dt,
        write: d(a.write_bytes, b.write_bytes) / dt,
        busy: (d(a.io_ms, b.io_ms) / (dt * 10.0)).clamp(0.0, 100.0),
        wait: if ios > 0.0 { d(a.wait_ms, b.wait_ms) / ios } else { 0.0 },
    }
}

/// the mount table escapes spaces and the like as `\040`
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let code = (b[i] == b'\\').then(|| s.get(i + 1..i + 4).and_then(|o| u8::from_str_radix(o, 8).ok())).flatten();
        match code {
            Some(c) => {
                out.push(c);
                i += 4;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `(device node, mount point)` of everything mounted from /dev
pub fn parse_mounts(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (src, at) = (f.next()?, f.next()?);
            src.starts_with("/dev/").then(|| (unescape(src), unescape(at)))
        })
        .collect()
}

fn read(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

fn usage(path: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(path).ok()?;
    // SAFETY: the struct is zeroed and c is a terminated string
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 || s.f_blocks == 0 {
            return None;
        }
        let unit = s.f_frsize as u64;
        Some(((s.f_blocks - s.f_bfree) as u64 * unit, s.f_blocks as u64 * unit))
    }
}

/// a partition (or a whole disk that carries a file system); `sys` is its /sys/block directory
fn part(sys: &Path, name: &str, mounts: &[(String, String)], swaps: &str) -> Part {
    let udev = read(format!("/run/udev/data/b{}", read(sys.join("dev"))));
    let prop = |k: &str| udev.lines().find_map(|l| l.strip_prefix("E:")?.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default().to_string();
    // an opened encrypted or LVM volume sits on top of the partition
    let mut nodes = vec![name.to_string()];
    nodes.extend(fs::read_dir(sys.join("holders")).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()));
    let mut at: Vec<String> = mounts.iter().filter(|m| nodes.iter().any(|n| m.0 == format!("/dev/{n}"))).map(|m| m.1.clone()).collect();
    at.sort_by_key(|p| (p.len(), p.clone()));
    let swap = nodes.iter().any(|n| swaps.lines().any(|l| l.split_whitespace().next() == Some(&format!("/dev/{n}"))));
    Part {
        name: name.to_string(),
        size: read(sys.join("size")).parse::<u64>().unwrap_or(0) * 512,
        fs: prop("ID_FS_TYPE"),
        label: prop("ID_FS_LABEL"),
        usage: at.first().and_then(|p| usage(p)),
        mounts: at,
        swap,
    }
}

fn temp(sys: &Path) -> Option<f64> {
    let dev = sys.join("device");
    // NVMe keeps hwmonN in the controller, SATA (module drivetemp) under hwmon/
    [dev.clone(), dev.join("hwmon")].iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).find_map(|e| {
        e.file_name().to_str()?.starts_with("hwmon").then(|| read(e.path().join("temp1_input")).parse::<f64>().ok())?.map(|t| t / 1000.0)
    })
}

/// disks with real hardware behind them: no zram, loop, dm, md, optical drives or empty card readers
fn physical(sys: &Path, name: &str) -> bool {
    sys.join("device").exists() && !name.starts_with("sr") && read(sys.join("size")).parse::<u64>().unwrap_or(0) > 0
}

pub fn read_all() -> Vec<Disk> {
    let stats = parse_diskstats(&fs::read_to_string("/proc/diskstats").unwrap_or_default());
    let mut mounts = parse_mounts(&fs::read_to_string("/proc/self/mounts").unwrap_or_default());
    // /dev/mapper/x and /dev/disk/by-*/x are links to the real node
    for m in &mut mounts {
        if let Ok(p) = fs::canonicalize(&m.0) {
            m.0 = p.to_string_lossy().into_owned();
        }
    }
    let swaps = read("/proc/swaps");
    let mut out: Vec<Disk> = fs::read_dir("/sys/block")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let (dev, sys) = (e.file_name().into_string().ok()?, e.path());
            if !physical(&sys, &dev) {
                return None;
            }
            let usb = fs::canonicalize(&sys).is_ok_and(|p| p.to_string_lossy().contains("/usb"));
            let kind = if usb {
                "USB"
            } else if dev.starts_with("nvme") {
                "NVMe"
            } else if read(sys.join("queue/rotational")) == "1" {
                "HDD"
            } else {
                "SSD"
            };
            let mut names: Vec<String> = fs::read_dir(&sys).into_iter().flatten().flatten().filter(|p| p.path().join("partition").exists()).filter_map(|p| p.file_name().into_string().ok()).collect();
            names.sort_by_key(|n| read(sys.join(n).join("partition")).parse::<u32>().unwrap_or(0));
            let mut parts: Vec<Part> = names.iter().map(|n| part(&sys.join(n), n, &mounts, &swaps)).collect();
            if parts.is_empty() {
                let whole = part(&sys, &dev, &mounts, &swaps);
                if !whole.fs.is_empty() || !whole.mounts.is_empty() {
                    parts.push(whole);
                }
            }
            Some(Disk {
                model: read(sys.join("device/model")),
                kind,
                size: read(sys.join("size")).parse::<u64>().unwrap_or(0) * 512,
                // asking a spinning disk for its temperature can wake it
                temp: if kind == "HDD" { None } else { temp(&sys) },
                parts,
                now: stats.get(&dev).copied().unwrap_or_default(),
                dev,
            })
        })
        .collect();
    out.sort_by(|a, b| a.dev.cmp(&b.dev));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_and_rates() {
        let a = parse_diskstats("259 0 nvme0n1 10 0 100 5 20 0 200 7 0 30 0\n")["nvme0n1"];
        assert_eq!(a, Counters { reads: 10, writes: 20, read_bytes: 51200, write_bytes: 102400, wait_ms: 12, io_ms: 30 });
        let b = Counters { reads: 20, writes: 30, read_bytes: a.read_bytes + 4000, wait_ms: 52, io_ms: 530, ..a };
        let r = rate("x", &a, &b, 2.0);
        assert_eq!((r.read, r.write, r.busy, r.wait), (2000.0, 0.0, 25.0, 2.0));
        assert_eq!(rate("x", &b, &b, 1.0).wait, 0.0);
    }

    #[test]
    fn mounts_from_dev_only_with_spaces() {
        let t = "proc /proc proc rw 0 0\n/dev/sdb1 /mnt/My\\040Games ntfs3 rw 0 0\n";
        assert_eq!(parse_mounts(t), vec![("/dev/sdb1".to_string(), "/mnt/My Games".to_string())]);
    }

    /// prints the disks of this machine
    #[test]
    #[ignore]
    fn real_disks() {
        println!("{:#?}", read_all());
    }
}
