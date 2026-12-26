//! Grouping processes the way the Windows Task Manager does: one row per program, its helper
//! processes folded under it. A process joins its parent's group until the parent is a launcher
//! (the init system, the compositor, the shell) rather than part of a program.
use crate::procs::Sample;
use std::collections::{HashMap, HashSet};

/// parents that start programs but are not part of any of them; a child of these is a group root
const LAUNCHERS: &[&str] = &[
    "systemd", "init", "kwin_wayland", "quickshell", "plasmashell", "kvarts-shelld", "kvarts-wmd",
    "kvarts-session", "kdeinit5", "login", "sshd", "dbus-daemon", "dbus-broker-lau", "gdm", "sddm",
];

/// the group of all kernel threads
pub const KERNEL: u32 = 2;

#[derive(Debug, PartialEq)]
pub struct Group {
    /// pid of the process the group is named after; `KERNEL` for kernel threads
    pub root: u32,
    /// indices into the samples; the root (when it exists) comes first
    pub members: Vec<usize>,
    /// some member owns a window
    pub app: bool,
}

fn root_of(i: usize, s: &[Sample], idx: &HashMap<u32, usize>) -> u32 {
    let mut cur = i;
    for _ in 0..64 {
        let p = &s[cur].p;
        if p.pid == KERNEL || p.ppid == KERNEL {
            return KERNEL;
        }
        if p.ppid <= 1 {
            return p.pid;
        }
        match idx.get(&p.ppid) {
            None => return p.pid,
            // a copy of the launcher itself (quickshell's own helpers) is part of it
            Some(&pi) if LAUNCHERS.contains(&s[pi].p.name.as_str()) && s[pi].p.name != p.name => return p.pid,
            Some(&pi) => cur = pi,
        }
    }
    s[cur].p.pid
}

pub fn build(samples: &[Sample], windows: &HashSet<u32>) -> Vec<Group> {
    let idx: HashMap<u32, usize> = samples.iter().enumerate().map(|(i, s)| (s.p.pid, i)).collect();
    let mut by_root: HashMap<u32, Vec<usize>> = HashMap::new();
    for i in 0..samples.len() {
        by_root.entry(root_of(i, samples, &idx)).or_default().push(i);
    }
    let mut out: Vec<Group> = by_root
        .into_iter()
        .map(|(root, mut members)| {
            // the root first, the rest by pid so the order does not jump between samples
            members.sort_by_key(|&i| (samples[i].p.pid != root, samples[i].p.pid));
            let app = members.iter().any(|&i| windows.contains(&samples[i].p.pid));
            Group { root, members, app }
        })
        .collect();
    out.sort_by_key(|g| g.root);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procs::Proc;

    fn s(pid: u32, ppid: u32, name: &str) -> Sample {
        Sample { p: Proc { pid, ppid, name: name.into(), ..Default::default() }, cpu: 0.0, disk: None }
    }

    #[test]
    fn helpers_join_their_program_and_launchers_split() {
        let v = vec![
            s(1, 0, "systemd"),
            s(100, 1, "systemd"),
            s(200, 100, "firefox"),
            s(201, 200, "Isolated Web Co"),
            s(202, 201, "Web Content"),
            s(300, 100, "ghostty"),
            s(301, 300, "zsh"),
        ];
        let g = build(&v, &HashSet::from([200]));
        let by = |root: u32| g.iter().find(|g| g.root == root).unwrap();
        assert_eq!(by(200).members.len(), 3);
        assert!(by(200).app);
        assert_eq!(by(300).members.len(), 2);
        assert!(!by(300).app);
        assert_eq!(by(100).members.len(), 1, "a child of systemd is a root; the user manager is its own group");
    }

    #[test]
    fn a_window_on_a_helper_makes_the_whole_group_an_app() {
        let v = vec![s(100, 1, "steam"), s(101, 100, "steamwebhelper")];
        assert!(build(&v, &HashSet::from([101]))[0].app);
    }

    #[test]
    fn kernel_threads_form_one_group_and_the_root_leads() {
        let v = vec![s(5, 2, "kworker"), s(2, 0, "kthreadd"), s(3, 2, "rcu_gp"), s(50, 1, "app"), s(40, 50, "child")];
        let g = build(&v, &HashSet::new());
        let k = g.iter().find(|g| g.root == KERNEL).unwrap();
        assert_eq!(k.members.len(), 3);
        let a = g.iter().find(|g| g.root == 50).unwrap();
        assert_eq!(v[a.members[0]].p.pid, 50);
    }

    #[test]
    fn a_launcher_copy_stays_with_its_launcher() {
        let v = vec![s(100, 1, "quickshell"), s(101, 100, "quickshell"), s(102, 100, "firefox")];
        let g = build(&v, &HashSet::new());
        assert_eq!(g.iter().find(|g| g.root == 100).unwrap().members.len(), 2);
        assert!(g.iter().any(|g| g.root == 102));
    }

    #[test]
    fn a_parent_loop_ends() {
        let v = vec![s(10, 11, "a"), s(11, 10, "b")];
        assert_eq!(build(&v, &HashSet::new()).iter().map(|g| g.members.len()).sum::<usize>(), 2);
    }
}
