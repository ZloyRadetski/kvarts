//! Values of the read-only `info` fields (the About page), by key.
use kvarts_config::i18n::{fill, tr};
use kvarts_config::release::Release;
use std::process::Command;

fn file(path: &str) -> String {
    std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).env("LC_ALL", "C").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// `NAME=value` / `name : value` out of a /proc or os-release style text
fn entry<'a>(text: &'a str, name: &str, sep: char) -> Option<&'a str> {
    text.lines().filter_map(|l| l.split_once(sep)).find(|(k, _)| k.trim() == name).map(|(_, v)| v.trim().trim_matches('"'))
}

fn gib(bytes: u64) -> String {
    format!("{:.0} {}", bytes as f64 / (1u64 << 30) as f64, tr("GiB"))
}

/// the marketing name lspci puts in the last brackets: "... Navi 31 [Radeon RX 7900 XT] (rev c8)"
fn gpu_name(line: &str) -> String {
    let dev = line.split_once(": ").map(|(_, d)| d).unwrap_or(line);
    let dev = dev.split(" (rev ").next().unwrap_or(dev).split(" (prog-if").next().unwrap_or(dev);
    match (dev.rfind('['), dev.rfind(']')) {
        (Some(a), Some(b)) if b > a && &dev[a + 1..b] != "AMD/ATI" => dev[a + 1..b].to_string(),
        _ => dev.to_string(),
    }
}

/// board makers leave these in the firmware tables of self-built computers
fn placeholder(s: &str) -> bool {
    s.is_empty() || ["System Product Name", "System manufacturer", "To Be Filled By O.E.M.", "Default string"].contains(&s)
}

/// memory and system disk as (used, total) in bytes, for the bars on the About page
pub fn usage() -> ((u64, u64), (u64, u64)) {
    let meminfo = file("/proc/meminfo");
    let kb = |n: &str| entry(&meminfo, n, ':').and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    let total = kb("MemTotal");
    let mem = (total.saturating_sub(kb("MemAvailable")), total);
    let df = output("df", &["-B1", "--output=avail,size", "/"]);
    let n: Vec<u64> = df.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    let disk = match n[..] {
        [free, size] => (size.saturating_sub(free), size),
        _ => (0, 0),
    };
    (mem, disk)
}

pub fn gib_text(bytes: u64) -> String {
    gib(bytes)
}

/// "0.2.0" for a published build; one built from the sources also names its commit: "0.2.0 (378708b)", "+" with changes
fn version(release: Option<Release>) -> String {
    let own = env!("CARGO_PKG_VERSION");
    let Some(info) = release else { return own.into() };
    let commit: String = info.commit.chars().take(7).collect();
    if info.how == "release" || commit.is_empty() {
        return own.into();
    }
    format!("{own} ({commit}{})", if info.commit.ends_with("-dirty") { "+" } else { "" })
}

pub fn value(key: &str) -> String {
    let v = match key {
        "about.os" => entry(&file("/etc/os-release"), "PRETTY_NAME", '=').unwrap_or("").to_string(),
        "about.kvarts" => version(Release::installed()),
        "about.kwin" => output("kwin_wayland", &["--version"]).trim_start_matches("kwin ").to_string(),
        "about.kernel" => file("/proc/sys/kernel/osrelease"),
        "about.host" => file("/proc/sys/kernel/hostname"),
        "about.model" => {
            let dmi = |n: &str| file(&format!("/sys/devices/virtual/dmi/id/{n}"));
            let model = Some(dmi("product_name")).filter(|p| !placeholder(p)).unwrap_or_else(|| dmi("board_name"));
            let maker = Some(dmi("sys_vendor")).filter(|p| !placeholder(p)).unwrap_or_else(|| dmi("board_vendor"));
            format!("{maker} {model}").trim().to_string()
        }
        "about.cpu" => {
            let info = file("/proc/cpuinfo");
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).to_string();
            entry(&info, "model name", ':').map(|m| fill(&tr("{name}, {n} threads"), &[("name", &m), ("n", &threads)])).unwrap_or_default()
        }
        "about.gpu" => output("lspci", &[])
            .lines()
            .filter(|l| ["VGA compatible controller", "3D controller", "Display controller"].iter().any(|c| l.contains(c)))
            .map(gpu_name)
            .collect::<Vec<_>>()
            .join(", "),
        "about.memory" => entry(&file("/proc/meminfo"), "MemTotal", ':')
            .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
            .map(|kb| gib(kb * 1024))
            .unwrap_or_default(),
        "about.disk" => {
            let df = output("df", &["-B1", "--output=avail,size", "/"]);
            let n: Vec<u64> = df.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            match n[..] {
                [free, size] => fill(&tr("{free} free of {size}"), &[("free", &gib(free)), ("size", &gib(size))]),
                _ => String::new(),
            }
        }
        "about.disks" => {
            let df = output("df", &["-B1", "--output=target,avail,size", "-x", "tmpfs", "-x", "devtmpfs", "-x", "squashfs", "-x", "overlay", "-x", "efivarfs", "-x", "tracefs"]);
            let mut seen = std::collections::HashSet::new();
            let mut parts = vec![];
            for line in df.lines().skip(1) {
                let mut cols = line.split_whitespace();
                let (Some(target), Some(avail), Some(size)) = (cols.next(), cols.next(), cols.next()) else { continue };
                if target.starts_with("/boot") || target.starts_with("/efi") || !seen.insert(target.to_string()) {
                    continue;
                }
                if let (Ok(free), Ok(total)) = (avail.parse::<u64>(), size.parse::<u64>()) {
                    if total < (1u64 << 30) {
                        continue;
                    }
                    parts.push(format!("{target}: {}", fill(&tr("{free} free of {size}"), &[("free", &gib(free)), ("size", &gib(total))])));
                }
            }
            parts.join(" · ")
        }
        "about.uptime" => {
            let min = file("/proc/uptime").split('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) / 60;
            let (d, h, m) = (min / 1440, min / 60 % 24, (min % 60).to_string());
            let (d, h) = (d.to_string(), h.to_string());
            if d == "0" {
                fill(&tr("{h} h {m} min"), &[("h", &h), ("m", &m)])
            } else {
                fill(&tr("{d} d {h} h"), &[("d", &d), ("h", &h)])
            }
        }
        _ => String::new(),
    };
    if v.is_empty() { "—".into() } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_the_graphics_card() {
        assert_eq!(gpu_name("03:00.0 VGA compatible controller: Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT] (rev c8)"), "Radeon RX 7900 XT");
        assert_eq!(gpu_name("00:02.0 VGA compatible controller: Red Hat, Inc. Virtio GPU (rev 01)"), "Red Hat, Inc. Virtio GPU");
        assert_eq!(entry("NAME=x\nPRETTY_NAME=\"Arch Linux\"", "PRETTY_NAME", '='), Some("Arch Linux"));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn gib_rounds_to_whole_units_with_the_translated_suffix() {
        let unit = tr("GiB");
        assert_eq!(gib(0), format!("0 {unit}"));
        assert_eq!(gib(GIB), format!("1 {unit}"));
        assert_eq!(gib(GIB * 14 / 10), format!("1 {unit}"));
        assert_eq!(gib(GIB * 16 / 10), format!("2 {unit}"));
        assert_eq!(gib(31 * GIB + GIB / 2 + 1), format!("32 {unit}"));
        assert_eq!(gib_text(64 * GIB), gib(64 * GIB));
    }

    #[test]
    fn gib_survives_the_largest_value() {
        assert!(gib(u64::MAX).starts_with("17179869184 "));
    }

    #[test]
    fn usage_is_consistent() {
        let ((mu, mt), (du, dt)) = usage();
        assert!(mu <= mt, "used memory {mu} exceeds total {mt}");
        assert!(du <= dt, "used disk {du} exceeds size {dt}");
        assert_eq!(mt % 1024, 0, "meminfo is in kB");
    }

    #[test]
    fn entry_reads_os_release_and_proc_styles() {
        let os = "NAME=\"CachyOS Linux\"\nPRETTY_NAME=\"CachyOS\"\nID=cachyos\n";
        assert_eq!(entry(os, "PRETTY_NAME", '='), Some("CachyOS"));
        assert_eq!(entry(os, "ID", '='), Some("cachyos"));
        assert_eq!(entry(os, "NAME", '='), Some("CachyOS Linux"));
        assert_eq!(entry(os, "MISSING", '='), None);
        let cpu = "processor\t: 0\nmodel name\t: AMD Ryzen 7 7800X3D 8-Core Processor\nflags\t\t: fpu vme\n";
        assert_eq!(entry(cpu, "model name", ':'), Some("AMD Ryzen 7 7800X3D 8-Core Processor"));
        assert_eq!(entry("MemTotal:       16384 kB\n", "MemTotal", ':'), Some("16384 kB"));
    }

    #[test]
    fn entry_matches_whole_names_only() {
        assert_eq!(entry("PRETTY_NAME=x\n", "NAME", '='), None);
        assert_eq!(entry("", "A", '='), None);
        assert_eq!(entry("no separator here", "A", '='), None);
        // only the first separator splits: values may contain it
        assert_eq!(entry("URL=http://a?b=c", "URL", '='), Some("http://a?b=c"));
        // the first matching line wins
        assert_eq!(entry("A=1\nA=2", "A", '='), Some("1"));
    }

    #[test]
    fn gpu_name_handles_vendor_shapes() {
        assert_eq!(gpu_name("01:00.0 VGA compatible controller: NVIDIA Corporation AD104 [GeForce RTX 4070] (rev a1)"), "GeForce RTX 4070");
        assert_eq!(gpu_name("00:02.0 VGA compatible controller: Intel Corporation Alder Lake-P GT2 [Iris Xe Graphics] (rev 0c)"), "Iris Xe Graphics");
        assert_eq!(gpu_name("65:00.0 Display controller: Advanced Micro Devices, Inc. [AMD/ATI] Phoenix1 (rev c1)"), "Advanced Micro Devices, Inc. [AMD/ATI] Phoenix1");
        assert_eq!(gpu_name("00:02.0 VGA compatible controller: Foo Bar (prog-if 00 [VGA controller])"), "Foo Bar");
        assert_eq!(gpu_name("Just a name"), "Just a name");
        assert_eq!(gpu_name(""), "");
    }

    #[test]
    fn gpu_name_ignores_unbalanced_brackets() {
        assert_eq!(gpu_name("x: weird ] name ["), "weird ] name [");
    }

    #[test]
    fn firmware_placeholders_are_recognised() {
        for p in ["", "System Product Name", "System manufacturer", "To Be Filled By O.E.M.", "Default string"] {
            assert!(placeholder(p), "{p:?}");
        }
        for p in ["ROG STRIX B650-A", "Dell Inc.", "system product name"] {
            assert!(!placeholder(p), "{p:?}");
        }
    }

    #[test]
    fn unknown_keys_and_blank_values_show_a_dash() {
        assert_eq!(value("about.no-such-key"), "—");
        assert_eq!(value(""), "—");
    }

    #[test]
    fn the_version_names_the_commit_only_of_a_build_from_sources() {
        let own = env!("CARGO_PKG_VERSION");
        let info = |commit: &str, how: &str| version(Some(Release { commit: commit.into(), how: how.into(), ..Default::default() }));
        assert_eq!(info("378708b9aa", "source"), format!("{own} (378708b)"));
        assert_eq!(info("378708b9aa-dirty", "source"), format!("{own} (378708b+)"));
        assert_eq!(info("378708b9aa", "release"), own);
        assert_eq!(info("", "source"), own);
        assert_eq!(version(None), own);
    }

    #[test]
    fn real_proc_values_are_filled_in_on_linux() {
        assert_ne!(value("about.kernel"), "—");
        assert_ne!(value("about.memory"), "—");
        assert!(value("about.memory").contains(&tr("GiB")));
    }

    #[test]
    fn file_of_missing_path_is_empty() {
        assert_eq!(file("/nonexistent/kvarts/test"), "");
        assert_eq!(output("/nonexistent/kvarts-binary", &[]), "");
    }
}
