//! Ending processes: the questions before it, the signal, the password for other users' processes, and the offer
//! to force what did not close by itself.
use crate::{MainWindow, State, actions, fill, group, procs, render, ss, tr, with_state};
use crate::actions::{Sent, Target};
use kvarts_config::admin;
use slint::ComponentHandle;
use std::time::Duration;

/// the session or the system stands on these: ending one is asked about, suspending one is refused
/// (names as the kernel keeps them, cut to 15 characters)
const VITAL: [&str; 19] = [
    "systemd", "init", "(sd-pam)", "kwin_wayland", "kwin_wayland_wr", "Xwayland", "kvarts-session", "dbus-broker", "dbus-broker-lau",
    "dbus-daemon", "greetd", "sddm", "sddm-helper", "gdm", "login", "polkitd", "systemd-logind", "systemd-journal", "systemd-udevd",
];

pub fn vital(name: &str) -> bool {
    VITAL.contains(&name)
}

/// how long a program gets to close by itself
const PATIENCE: Duration = Duration::from_secs(3);

/// a signal waiting for the user's yes
pub struct Ask {
    targets: Vec<Target>,
    sig: i32,
}

/// the first names, each once, and how many more there are
fn names<'a>(all: impl Iterator<Item = &'a Target>) -> String {
    let mut v: Vec<&str> = vec![];
    for t in all {
        if !v.contains(&t.name.as_str()) {
            v.push(&t.name);
        }
    }
    let more = v.len().saturating_sub(4);
    let shown = v[..v.len() - more].join(", ");
    if more > 0 { fill(&tr("{names} and {n} more"), &[("names", &shown), ("n", &more)]) } else { shown }
}

/// The processes of a request in the order they get the signal. Pid 1 and the kernel's threads take no signals;
/// this window goes last, or it would leave the rest of its own list undone.
fn targets(samples: &[procs::Sample], pids: impl Iterator<Item = u32>, me: u32) -> Vec<Target> {
    let mut v: Vec<Target> = pids
        .filter_map(|pid| samples.iter().find(|s| s.p.pid == pid))
        .filter(|s| s.p.pid > 1 && s.p.pid != group::KERNEL && s.p.ppid != group::KERNEL)
        .map(|s| Target { pid: s.p.pid, start: s.p.start, name: s.p.name.clone() })
        .collect();
    v.sort_by_key(|t| t.pid == me);
    v
}

fn ask(ui: &MainWindow, st: &mut State, title: String, text: String, yes: String, enter: bool, ask: Ask) {
    ui.set_ask_title(ss(title));
    ui.set_ask_text(ss(text));
    ui.set_ask_yes(ss(yes));
    ui.set_ask_enter(enter);
    st.ask = Some(ask);
    ui.set_overlay(4);
}

pub fn task(ui: &MainWindow, st: &mut State, force: bool) {
    if ui.get_tab() == 3 {
        crate::now::leaving(st);
    }
    let pids = crate::act::selected_pids(st, ui.get_tab());
    let list = st.frame.as_ref().map(|f| targets(&f.samples, pids.into_iter(), std::process::id())).unwrap_or_default();
    request(ui, st, list, if force { libc::SIGKILL } else { libc::SIGTERM }, false);
}

pub fn tree(ui: &MainWindow, st: &mut State) {
    let mut pids: Vec<u32> = vec![];
    let mut list = vec![];
    if let Some(f) = &st.frame {
        for root in crate::act::selected_pids(st, ui.get_tab()) {
            for p in actions::tree(&f.samples, root) {
                if !pids.contains(&p) {
                    pids.push(p);
                }
            }
        }
        // children first, so a parent cannot start new ones while its tree is being cut
        list = targets(&f.samples, pids.into_iter().rev(), std::process::id());
    }
    request(ui, st, list, libc::SIGKILL, true);
}

fn request(ui: &MainWindow, st: &mut State, list: Vec<Target>, sig: i32, tree: bool) {
    if list.is_empty() {
        st.msg = tr("This one cannot be ended");
        return render(ui, st);
    }
    let danger = names(list.iter().filter(|t| vital(&t.name)));
    if !danger.is_empty() {
        let text = fill(
            &tr("The session or the whole system depends on: {names}. Ending it can close every window or log you out, and unsaved work will be lost."),
            &[("names", &danger)],
        );
        ask(ui, st, tr("End a system process?"), text, tr("End anyway"), true, Ask { targets: list, sig });
    } else if tree {
        let text = fill(
            &tr("Processes to stop at once: {n} ({names}). They get no chance to save anything."),
            &[("n", &list.len()), ("names", &names(list.iter().rev()))],
        );
        ask(ui, st, tr("End the whole tree?"), text, tr("End tree"), true, Ask { targets: list, sig });
    } else {
        send(ui, st, list, sig);
    }
}

/// the user said yes
pub fn confirmed(ui: &MainWindow, st: &mut State) {
    ui.set_overlay(0);
    if let Some(a) = st.ask.take() {
        send(ui, st, a.targets, a.sig);
    }
}

fn send(ui: &MainWindow, st: &mut State, list: Vec<Target>, sig: i32) {
    let of = list.len();
    let (mut ours, mut foreign, mut failed) = (vec![], vec![], 0);
    for t in list {
        match actions::signal(&t, sig) {
            Sent::Yes => ours.push(t),
            Sent::Gone => {}
            Sent::Denied => foreign.push(t),
            Sent::Failed => failed += 1,
        }
    }
    st.msg = if failed > 0 { fill(&tr("Could not stop {n} of {m} processes"), &[("n", &failed), ("m", &of)]) } else { String::new() };
    if sig == libc::SIGTERM && !ours.is_empty() {
        offer_force(ui, ours, PATIENCE);
    }
    if !foreign.is_empty() {
        as_admin(ui, st, foreign, sig);
    }
    render(ui, st);
}

/// other users' processes: the password window shows the command, so nothing is asked here first
fn as_admin(ui: &MainWindow, st: &mut State, list: Vec<Target>, sig: i32) {
    if st.admin_busy {
        st.msg = tr("Answer the password window first");
        return;
    }
    // kill checks the second number itself, so a pid reused while the password is typed is left alone
    let args: Vec<String> = ["-s".into(), if sig == libc::SIGKILL { "KILL".into() } else { "TERM".to_string() }]
        .into_iter()
        .chain(list.iter().filter_map(|t| Some(format!("{}:{}", t.pid, actions::handle_id(t)?))))
        .collect();
    if args.len() == 2 {
        return;
    }
    st.admin_busy = true;
    st.msg = tr("These processes belong to another user: the administrator password is needed");
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let out = admin::run("/usr/bin/kill", &args);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            with_state(|st| {
                st.admin_busy = false;
                let sent = out == admin::Outcome::Done;
                st.msg = match out {
                    admin::Outcome::Done => String::new(),
                    admin::Outcome::Refused => tr("Not ended: no administrator rights"),
                    // some may have ended by themselves meanwhile; only the ones still there are a failure
                    admin::Outcome::Failed(why) => match list.iter().filter(|t| actions::alive(t)).count() {
                        0 => String::new(),
                        n => format!("{}. {why}", fill(&tr("Could not stop {n} of {m} processes"), &[("n", &n), ("m", &list.len())])),
                    },
                };
                if sent && sig == libc::SIGTERM {
                    offer_force(&ui, list, PATIENCE);
                }
                render(&ui, st);
            });
        });
    });
}

/// come back later and ask about those that are still running
fn offer_force(ui: &MainWindow, list: Vec<Target>, after: Duration) {
    let weak = ui.as_weak();
    slint::Timer::single_shot(after, move || {
        let Some(ui) = weak.upgrade() else { return };
        let left: Vec<Target> = list.into_iter().filter(actions::alive).collect();
        if left.is_empty() {
            return;
        }
        // never replace a menu or a dialog the user is in
        if ui.get_overlay() != 0 {
            return offer_force(&ui, left, Duration::from_secs(1));
        }
        with_state(|st| {
            let text = fill(
                &tr("Still running: {names}. It may be saving or waiting for your answer in its window. Forcing it loses unsaved work."),
                &[("names", &names(left.iter()))],
            );
            // it opens by itself, so Enter meant for something else must not agree to it
            ask(&ui, st, tr("The program did not close"), text, tr("Force quit"), false, Ask { targets: left, sig: libc::SIGKILL });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procs::{Proc, Sample};

    fn s(pid: u32, ppid: u32, name: &str) -> Sample {
        Sample { p: Proc { pid, ppid, name: name.into(), ..Default::default() }, cpu: 0.0, disk: None }
    }

    #[test]
    fn the_kernel_is_left_out_and_this_window_goes_last() {
        let v = [s(1, 0, "systemd"), s(2, 0, "kthreadd"), s(9, 2, "kworker"), s(50, 1, "me"), s(60, 1, "a")];
        let t = targets(&v, [1, 2, 9, 50, 60, 777].into_iter(), 50);
        assert_eq!(t.iter().map(|t| t.pid).collect::<Vec<_>>(), [60, 50]);
    }

    #[test]
    fn names_are_listed_once_and_cut() {
        let t: Vec<Target> = ["a", "a", "b", "c", "d", "e", "f"].iter().map(|n| Target { pid: 5, start: 0, name: n.to_string() }).collect();
        assert_eq!(names(t[..3].iter()), "a, b");
        assert!(names(t.iter()).starts_with("a, b, c, d") && names(t.iter()).contains('2'));
    }

    #[test]
    fn vital_names_fit_what_the_kernel_keeps() {
        assert!(VITAL.iter().all(|n| n.len() <= 15));
        assert!(vital("kwin_wayland") && !vital("firefox"));
    }
}
