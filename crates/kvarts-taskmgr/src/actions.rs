//! What can be done to a process: signals, priority, CPU affinity. All through plain syscalls on the
//! pids read from /proc; a process we do not own just answers EPERM.
use crate::procs::{Sample, parse_stat};
use std::{
    collections::HashMap,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::MetadataExt,
    },
};

/// the five Windows levels as nice values
pub const LEVELS: [i32; 5] = [19, 10, 0, -5, -10];

/// level index 0 (low) .. 4 (high) of a nice value
pub fn level_of(nice: i32) -> usize {
    match nice {
        15.. => 0,
        5..=14 => 1,
        -4..=4 => 2,
        -9..=-5 => 3,
        _ => 4,
    }
}

/// `pid` and everything below it, children after their parent
pub fn tree(samples: &[Sample], pid: u32) -> Vec<u32> {
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for s in samples {
        kids.entry(s.p.ppid).or_default().push(s.p.pid);
    }
    let (mut out, mut at) = (vec![pid], 0);
    while at < out.len() && out.len() < samples.len() + 1 {
        if let Some(k) = kids.get(&out[at]) {
            for c in k {
                if !out.contains(c) {
                    out.push(*c);
                }
            }
        }
        at += 1;
    }
    out
}

/// the threads of a process; priority and affinity belong to a thread on Linux, a program means all of them
pub fn threads(pid: u32) -> Vec<u32> {
    let t: Vec<u32> = std::fs::read_dir(format!("/proc/{pid}/task"))
        .map(|d| d.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect())
        .unwrap_or_default();
    if t.is_empty() { vec![pid] } else { t }
}

/// a thread that ended between listing and changing it is not a failure
fn gone() -> bool {
    std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// A process as the user saw it. Pids are reused, so the start time goes with the number.
#[derive(Debug, Clone)]
pub struct Target {
    pub pid: u32,
    pub start: u64,
    pub name: String,
}

#[derive(Debug, PartialEq)]
pub enum Sent {
    Yes,
    /// it has ended already, whoever has its number now
    Gone,
    /// another user's
    Denied,
    Failed,
}

/// A handle on exactly this process: it is opened first and the start time compared after, so from here on the
/// number cannot pass to another process unnoticed.
fn handle(t: &Target) -> Option<OwnedFd> {
    // SAFETY: pidfd_open(2) returns a new descriptor that is ours, or -1
    let fd = unsafe {
        let fd = libc::syscall(libc::SYS_pidfd_open, t.pid as libc::pid_t, 0);
        if fd < 0 {
            return None;
        }
        OwnedFd::from_raw_fd(fd as i32)
    };
    alive(t).then_some(fd)
}

/// still running (a zombie has ended, only its parent has not noticed)
pub fn alive(t: &Target) -> bool {
    std::fs::read_to_string(format!("/proc/{}/stat", t.pid))
        .ok()
        .and_then(|s| parse_stat(&s))
        .is_some_and(|s| s.start == t.start && !matches!(s.state, 'Z' | 'X'))
}

/// the number that tells this process from a later one with the same pid; `kill` of util-linux takes it after the pid
pub fn handle_id(t: &Target) -> Option<u64> {
    std::fs::File::from(handle(t)?).metadata().ok().map(|m| m.ino())
}

pub fn signal(t: &Target, sig: i32) -> Sent {
    let Some(fd) = handle(t) else { return if alive(t) { Sent::Failed } else { Sent::Gone } };
    // SAFETY: pidfd_send_signal(2) on a live descriptor, no siginfo, no flags
    if unsafe { libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), sig, std::ptr::null::<libc::siginfo_t>(), 0) } == 0 {
        return Sent::Yes;
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Sent::Gone,
        Some(libc::EPERM) => Sent::Denied,
        _ => Sent::Failed,
    }
}

/// true when every thread took the new value
pub fn set_nice(pid: u32, nice: i32) -> bool {
    threads(pid).into_iter().fold(true, |ok, t| {
        // SAFETY: setpriority(2) on a thread id
        ok & (unsafe { libc::setpriority(libc::PRIO_PROCESS, t, nice) } == 0 || gone())
    })
}

pub fn cpu_count() -> usize {
    // SAFETY: sysconf has no preconditions
    (unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) }).max(1) as usize
}

/// which CPUs the main thread may run on
pub fn get_affinity(pid: u32) -> Option<Vec<bool>> {
    // SAFETY: the set is zeroed and sized for sched_getaffinity
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(pid as i32, std::mem::size_of::<libc::cpu_set_t>(), &mut set) != 0 {
            return None;
        }
        Some((0..cpu_count()).map(|c| libc::CPU_ISSET(c, &set)).collect())
    }
}

pub fn set_affinity(pid: u32, on: &[bool]) -> bool {
    // SAFETY: the set is zeroed and filled with CPU_SET before sched_setaffinity reads it
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for (c, _) in on.iter().enumerate().filter(|(_, o)| **o) {
            libc::CPU_SET(c, &mut set);
        }
        threads(pid).into_iter().fold(true, |ok, t| ok & (libc::sched_setaffinity(t as i32, std::mem::size_of::<libc::cpu_set_t>(), &set) == 0 || gone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procs::Proc;

    fn s(pid: u32, ppid: u32) -> Sample {
        Sample { p: Proc { pid, ppid, ..Default::default() }, cpu: 0.0, disk: None }
    }

    #[test]
    fn the_tree_is_the_process_and_all_below() {
        let v = vec![s(1, 0), s(10, 1), s(11, 10), s(12, 11), s(13, 10), s(20, 1)];
        let mut t = tree(&v, 10);
        assert_eq!(t[0], 10);
        t.sort();
        assert_eq!(t, vec![10, 11, 12, 13]);
    }

    #[test]
    fn a_parent_loop_does_not_hang_the_tree() {
        let v = vec![s(10, 11), s(11, 10)];
        assert_eq!(tree(&v, 10).len(), 2);
    }

    fn target(pid: u32) -> Target {
        let start = parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap()).unwrap().start;
        Target { pid, start, name: String::new() }
    }

    #[test]
    fn a_signal_reaches_only_the_process_that_was_seen() {
        let mut c = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let t = target(c.id());
        let reused = Target { start: t.start + 1, ..t.clone() };
        assert_eq!(signal(&reused, libc::SIGKILL), Sent::Gone);
        assert!(alive(&t) && handle_id(&t).is_some() && handle_id(&reused).is_none());
        assert_eq!(signal(&t, libc::SIGKILL), Sent::Yes);
        c.wait().unwrap();
        assert!(!alive(&t));
        assert_eq!(signal(&t, libc::SIGKILL), Sent::Gone);
    }

    #[test]
    fn levels_round_trip() {
        for (i, n) in LEVELS.iter().enumerate() {
            assert_eq!(level_of(*n), i);
        }
        assert_eq!(level_of(-2), 2);
    }

    #[test]
    fn own_affinity_is_readable_and_resettable() {
        let me = std::process::id();
        let a = get_affinity(me).expect("own mask");
        assert!(a.iter().any(|c| *c));
        assert!(set_affinity(me, &a));
    }
}
