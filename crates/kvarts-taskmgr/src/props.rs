//! What the Properties dialog shows beyond the table: read once, when it is opened.
use crate::procs;
use std::path::PathBuf;

pub struct Details {
    pub program: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
    /// seconds since 1970
    pub started: Option<i64>,
    pub cpu_seconds: u64,
    /// descriptors held, and the files among them; `None` when /proc/<pid>/fd is closed to us
    pub files: Option<(usize, Vec<String>)>,
}

/// the executable behind a process; a replaced one keeps its old folder
pub fn program(pid: u32) -> Option<PathBuf> {
    let p = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let text = p.to_string_lossy();
    Some(match text.strip_suffix(" (deleted)") {
        Some(t) => PathBuf::from(t),
        None => p,
    })
}

fn clock_ticks() -> u64 {
    // SAFETY: sysconf has no preconditions
    (unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).max(1) as u64
}

fn boot_time() -> Option<i64> {
    std::fs::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()
}

pub fn read(pid: u32) -> Details {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|t| procs::parse_stat(&t));
    let started = stat.as_ref().zip(boot_time()).map(|(s, b)| b + (s.start / clock_ticks()) as i64);
    let files = std::fs::read_dir(format!("/proc/{pid}/fd")).ok().map(|d| {
        let targets: Vec<String> = d.flatten().filter_map(|e| std::fs::read_link(e.path()).ok()).map(|p| p.to_string_lossy().into_owned()).collect();
        let held = targets.len();
        // sockets, pipes and the like have no path
        let mut files: Vec<String> = targets.into_iter().filter(|t| t.starts_with('/')).collect();
        files.sort();
        files.dedup();
        (held, files)
    });
    Details {
        program: program(pid),
        cwd: std::fs::read_link(format!("/proc/{pid}/cwd")).ok(),
        started,
        cpu_seconds: stat.map(|s| s.ticks / clock_ticks()).unwrap_or(0),
        files,
    }
}

/// `2026-12-16 14:03:59` in the local time zone
pub fn local_time(t: i64) -> String {
    let t = t as libc::time_t;
    // SAFETY: localtime_r fills the struct we own
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// `1:02:03`
pub fn duration(s: u64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_own_process_has_everything() {
        let d = read(std::process::id());
        assert!(d.program.is_some() && d.cwd.is_some() && d.started.is_some());
        assert!(d.files.is_some_and(|f| f.0 > 0));
        assert_eq!(duration(3723), "1:02:03");
    }
}
