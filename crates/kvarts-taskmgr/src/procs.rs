//! Reading processes out of /proc. No privileges needed: what a process hides (other users' `io`) shows as `None`.
use std::collections::HashMap;
use std::fs;

const PAGE: u64 = 4096;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub state: char,
    pub nice: i32,
    pub uid: u32,
    pub threads: u32,
    pub rss: u64,
    /// utime + stime, in ticks
    pub ticks: u64,
    /// start time in ticks since boot: pid + start identify a process for good
    pub start: u64,
    pub cmd: String,
    /// bytes read / written since start; `None` when /proc/<pid>/io is closed to us
    pub io: Option<(u64, u64)>,
}

/// the fields of `/proc/<pid>/stat` we use; the name sits in parentheses and may hold spaces and `)`
#[derive(Debug, PartialEq)]
pub struct Stat {
    pub name: String,
    pub state: char,
    pub ppid: u32,
    pub ticks: u64,
    pub start: u64,
    pub nice: i32,
    pub threads: u32,
    pub rss_pages: u64,
}

pub fn parse_stat(text: &str) -> Option<Stat> {
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    let name = text.get(open + 1..close)?.to_string();
    let rest: Vec<&str> = text.get(close + 1..)?.split_whitespace().collect();
    // rest[0] is field 3 (state); field n is rest[n - 3]
    let f = |n: usize| rest.get(n - 3).copied();
    Some(Stat {
        name,
        state: f(3)?.chars().next()?,
        ppid: f(4)?.parse().ok()?,
        ticks: f(14)?.parse::<u64>().ok()? + f(15)?.parse::<u64>().ok()?,
        start: f(22)?.parse().ok()?,
        nice: f(19)?.parse().ok()?,
        threads: f(20)?.parse().ok()?,
        rss_pages: f(24)?.parse::<i64>().ok()?.max(0) as u64,
    })
}

#[cfg(test)]
pub fn parse_uid(status: &str) -> Option<u32> {
    status.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().next()?.parse().ok()
}

pub fn parse_io(text: &str) -> Option<(u64, u64)> {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key))?.trim().parse::<u64>().ok();
    Some((get("read_bytes:")?, get("write_bytes:")?))
}

/// uid -> user name out of /etc/passwd text
pub fn parse_passwd(text: &str) -> HashMap<u32, String> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split(':');
            let name = p.next()?;
            let uid = p.nth(1)?.parse().ok()?;
            Some((uid, name.to_string()))
        })
        .collect()
}

/// Reads /proc. The owner and the command line of a process never change, so they are read once per
/// (pid, start time) instead of every second.
#[derive(Default)]
pub struct Reader {
    fixed: HashMap<u32, (u64, u32, String)>,
}

impl Reader {
    pub fn read_all(&mut self) -> Vec<Proc> {
        let Ok(dir) = fs::read_dir("/proc") else { return vec![] };
        let out: Vec<Proc> = dir
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
            .filter_map(|pid| self.read_one(pid))
            .collect();
        if self.fixed.len() > out.len() {
            let alive: std::collections::HashSet<u32> = out.iter().map(|p| p.pid).collect();
            self.fixed.retain(|pid, _| alive.contains(pid));
        }
        out
    }

    fn read_one(&mut self, pid: u32) -> Option<Proc> {
        use std::os::unix::fs::MetadataExt;
        let base = format!("/proc/{pid}");
        let st = parse_stat(&fs::read_to_string(format!("{base}/stat")).ok()?)?;
        let known = self.fixed.get(&pid).filter(|k| k.0 == st.start);
        let (uid, cmd) = match known {
            Some(k) => (k.1, k.2.clone()),
            None => {
                // the owner of /proc/<pid> is the process's effective uid
                let uid = fs::metadata(&base).map(|m| m.uid()).unwrap_or(0);
                let cmd = fs::read(format!("{base}/cmdline"))
                    .map(|b| String::from_utf8_lossy(&b).split('\0').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                // kernel threads have no command line: show the name in brackets in the command column
                let cmd = if cmd.is_empty() { format!("[{}]", st.name) } else { cmd };
                self.fixed.insert(pid, (st.start, uid, cmd.clone()));
                (uid, cmd)
            }
        };
        let io = fs::read_to_string(format!("{base}/io")).ok().and_then(|s| parse_io(&s));
        Some(Proc {
            pid,
            ppid: st.ppid,
            cmd,
            name: st.name,
            state: st.state,
            nice: st.nice,
            uid,
            threads: st.threads,
            rss: st.rss_pages * PAGE,
            ticks: st.ticks,
            start: st.start,
            io,
        })
    }
}

/// A process with the rates measured between two samples.
#[derive(Debug, Clone)]
pub struct Sample {
    pub p: Proc,
    /// share of the whole machine (all cores = 100 %)
    pub cpu: f64,
    /// bytes per second, `None` when unknown
    pub disk: Option<f64>,
}

#[derive(Default)]
pub struct Sampler {
    last: HashMap<u32, (u64, u64, Option<(u64, u64)>)>,
    last_total: Option<u64>,
    last_at: Option<std::time::Instant>,
}

impl Sampler {
    /// Take a sample. `now` is the time of `procs`, `total` the CPU jiffies of /proc/stat at that moment.
    pub fn feed(&mut self, procs: Vec<Proc>, total: u64, now: std::time::Instant) -> (Vec<Sample>, f64) {
        let dt = self.last_at.map(|t| now.duration_since(t).as_secs_f64()).unwrap_or(0.0);
        let dtotal = self.last_total.map(|t| total.saturating_sub(t)).unwrap_or(0) as f64;
        let out = procs
            .iter()
            .map(|p| {
                let old = self.last.get(&p.pid).filter(|o| o.1 == p.start && o.0 <= p.ticks);
                let cpu = match old {
                    Some(o) if dtotal > 0.0 => ((p.ticks - o.0) as f64 / dtotal * 100.0).min(100.0),
                    _ => 0.0,
                };
                let disk = match (old.and_then(|o| o.2), p.io) {
                    (Some((r0, w0)), Some((r1, w1))) if dt > 0.0 => {
                        Some((r1.saturating_sub(r0) + w1.saturating_sub(w0)) as f64 / dt)
                    }
                    _ => None,
                };
                (cpu, disk)
            })
            .collect::<Vec<_>>();
        let all = out.iter().map(|s| s.0).sum::<f64>().min(100.0);
        self.last = procs.iter().map(|p| (p.pid, (p.ticks, p.start, p.io))).collect();
        let out = procs.into_iter().zip(out).map(|(p, (cpu, disk))| Sample { p, cpu, disk }).collect::<Vec<_>>();
        self.last_total = Some(total);
        self.last_at = Some(now);
        (out, all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_with_spaces_and_parens_in_the_name() {
        let t = "42 (Web (Content) x) S 7 42 42 0 -1 4194560 100 0 0 0 30 12 0 0 20 -5 5 0 1000 123456 250 18446744073709551615";
        let s = parse_stat(t).unwrap();
        assert_eq!(s.name, "Web (Content) x");
        assert_eq!((s.state, s.ppid, s.ticks, s.nice, s.threads, s.rss_pages), ('S', 7, 42, -5, 5, 250));
    }

    #[test]
    fn broken_stat_is_none() {
        assert_eq!(parse_stat("42 (x"), None);
        assert_eq!(parse_stat("42 (x) S 1"), None);
    }

    #[test]
    fn status_io_passwd() {
        assert_eq!(parse_uid("Name:\tx\nUid:\t1000\t1000\t1000\t1000\n"), Some(1000));
        assert_eq!(parse_io("rchar: 1\nread_bytes: 4096\nwrite_bytes: 8192\n"), Some((4096, 8192)));
        assert_eq!(parse_passwd("root:x:0:0::/root:/bin/sh\nme:x:1000:1000::/h:/bin/fish\n").get(&1000).map(String::as_str), Some("me"));
    }

    fn proc(pid: u32, ticks: u64, io: Option<(u64, u64)>) -> Proc {
        Proc { pid, ticks, io, ..Default::default() }
    }

    #[test]
    fn sampler_gives_cpu_share_and_disk_rate() {
        let mut s = Sampler::default();
        let t0 = std::time::Instant::now();
        s.feed(vec![proc(1, 100, Some((0, 0)))], 1000, t0);
        let (out, all) = s.feed(
            vec![proc(1, 150, Some((1000, 1000))), proc(2, 5, None)],
            1200,
            t0 + std::time::Duration::from_secs(2),
        );
        assert_eq!(out[0].cpu, 25.0);
        assert_eq!(out[0].disk, Some(1000.0));
        assert_eq!(out[1].cpu, 0.0, "a new process has no baseline");
        assert_eq!(out[1].disk, None);
        assert_eq!(all, 25.0);
    }

    #[test]
    fn a_reused_pid_with_fewer_ticks_is_a_new_process() {
        let mut s = Sampler::default();
        let t0 = std::time::Instant::now();
        s.feed(vec![proc(1, 900, None)], 1000, t0);
        let (out, _) = s.feed(vec![proc(1, 3, None)], 1100, t0 + std::time::Duration::from_secs(1));
        assert_eq!(out[0].cpu, 0.0);
    }

    #[test]
    fn reads_this_very_process() {
        let me = std::process::id();
        assert!(Reader::default().read_all().iter().any(|p| p.pid == me));
    }
}
