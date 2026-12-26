//! Time zones for the shell: QML cannot tell the time anywhere but here (no `Intl`, `timeZone` is ignored), so
//! `TimeZones` (Kvarts) asks for the offsets. The rules are the system's (/usr/share/zoneinfo, read by libc).
use std::io::Read;

const ROOT: &str = "/usr/share/zoneinfo";

unsafe extern "C" {
    fn tzset();
}

/// a name of the zone database, not a path out of it and not a POSIX rule (libc takes anything, as UTC)
fn known(name: &str) -> bool {
    let plain = !name.starts_with('/') && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-+".contains(&b));
    let mut magic = [0; 4];
    plain && std::fs::File::open(format!("{ROOT}/{name}")).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && &magic == b"TZif"
}

/// seconds east of UTC at `at`; None for a name the database does not have. Sets TZ: one thread only.
fn offset(name: &str, at: libc::time_t) -> Option<i64> {
    if !known(name) {
        return None;
    }
    // SAFETY: the process has one thread, so nothing reads TZ meanwhile; `tm` is written before it is read
    unsafe {
        std::env::set_var("TZ", format!(":{name}"));
        tzset();
        let mut tm: libc::tm = std::mem::zeroed();
        (!libc::localtime_r(&at, &mut tm).is_null()).then_some(tm.tm_gmtoff as i64)
    }
}

fn now() -> libc::time_t {
    // SAFETY: a null argument asks for the value alone
    unsafe { libc::time(std::ptr::null_mut()) }
}

fn print<'a>(names: impl Iterator<Item = &'a str>) {
    let at = now();
    for name in names {
        if let Some(o) = offset(name, at) {
            println!("{name}\t{o}");
        }
    }
}

pub fn run(names: &[&str]) -> i32 {
    print(names.iter().copied());
    0
}

/// every zone of a place, by name
pub fn list() -> i32 {
    let Ok(tab) = std::fs::read_to_string(format!("{ROOT}/zone.tab")) else {
        eprintln!("kvarts-ctl: no {ROOT}/zone.tab (install tzdata)");
        return 1;
    };
    let mut names: Vec<&str> = tab.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').nth(2)).collect();
    names.push("UTC");
    names.sort_unstable();
    print(names.into_iter());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_come_from_the_zone_database() {
        // 2026-01-15 and 2026-07-15, noon UTC: Berlin moves its clocks, Tokyo does not
        let (winter, summer) = (1_768_478_400, 1_784_116_800);
        assert_eq!(offset("Europe/Berlin", winter), Some(3600));
        assert_eq!(offset("Europe/Berlin", summer), Some(7200));
        assert_eq!(offset("Asia/Tokyo", summer), Some(32400));
        assert_eq!(offset("Asia/Kolkata", summer), Some(19800));
        for bad in ["Nowhere/City", "../../../etc/passwd", "/etc/localtime", "UTC0", "Europe", ""] {
            assert_eq!(offset(bad, winter), None, "{bad}");
        }
    }
}
