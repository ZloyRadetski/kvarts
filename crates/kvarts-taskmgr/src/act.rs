//! What the user does with the selected process: the context menu, the keyboard and the buttons.
use crate::{MainWindow, MenuItem, Prop, ProcRow, State, actions, actions::Sent, end, fill, group, level_name, on, on0, props, render, saved, ss, tr, trc};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

/// menu actions; the levels and the columns take a range each
const END: i32 = 0;
const FORCE: i32 = 1;
const TREE: i32 = 2;
const SUSPEND: i32 = 3;
const RESUME: i32 = 4;
const AFFINITY: i32 = 5;
const FOLDER: i32 = 6;
const COPY: i32 = 7;
const PROPS: i32 = 8;
const LEVEL: i32 = 10;
const COLUMN: i32 = 20;

/// stopping one the session stands on would freeze it, with nothing left to resume it from
fn may_suspend(pid: u32, name: &str) -> bool {
    pid > 1 && pid != std::process::id() && !end::vital(name)
}

/// the pids behind the selection on the current tab
pub fn selected_pids(st: &State, tab: i32) -> Vec<u32> {
    let Some(f) = &st.frame else { return vec![] };
    match (tab, st.sel_proc, st.sel_detail) {
        (0, Some((1, root)), _) if root != group::KERNEL => group::build(&f.samples, &f.windows)
            .iter()
            .find(|g| g.root == root)
            .map(|g| g.members.iter().map(|&i| f.samples[i].p.pid).collect())
            .unwrap_or_default(),
        (0, Some((2, pid)), _) => vec![pid],
        (2, _, Some(pid)) => vec![pid],
        (3, ..) => crate::now::pids(st),
        _ => vec![],
    }
}

/// the one process that stands for the selection: a group's root
fn main_pid(st: &State, tab: i32) -> Option<u32> {
    let pids = selected_pids(st, tab);
    let named = match (tab, st.sel_proc) {
        (0, Some((1, root))) => Some(root),
        (3, _) => st.now.sel.map(|k| k.0),
        _ => None,
    };
    named.filter(|r| pids.contains(r)).or_else(|| pids.first().copied())
}

fn sample(st: &State, pid: u32) -> Option<&crate::procs::Sample> {
    st.frame.as_ref()?.samples.iter().find(|s| s.p.pid == pid)
}

fn target(s: &crate::procs::Sample) -> actions::Target {
    actions::Target { pid: s.p.pid, start: s.p.start, name: s.p.name.clone() }
}

/// it is the process the list shows, not a later one that got its number
fn still(st: &State, pid: u32) -> bool {
    sample(st, pid).is_some_and(|s| actions::alive(&target(s)))
}

pub fn pause_or_go(ui: &MainWindow, st: &mut State, stop: bool) {
    let mut pids = selected_pids(st, ui.get_tab());
    if stop {
        pids.retain(|p| sample(st, *p).is_some_and(|s| may_suspend(*p, &s.p.name)));
    }
    if pids.is_empty() {
        st.msg = tr("This one cannot be suspended");
    } else {
        let sig = if stop { libc::SIGSTOP } else { libc::SIGCONT };
        let failed = pids
            .iter()
            .filter_map(|p| sample(st, *p))
            .map(target)
            .filter(|t| matches!(actions::signal(t, sig), Sent::Denied | Sent::Failed))
            .count();
        st.msg = if failed > 0 {
            fill(&tr("Could not suspend or resume {n} of {m} processes (they belong to someone else?)"), &[("n", &failed), ("m", &pids.len())])
        } else {
            String::new()
        };
    }
    render(ui, st);
}

fn set_level(ui: &MainWindow, st: &mut State, level: usize) {
    let nice = actions::LEVELS[level.min(4)];
    let pids = selected_pids(st, ui.get_tab());
    let failed = pids.iter().filter(|p| still(st, **p) && !actions::set_nice(**p, nice)).count();
    st.msg = if failed > 0 { tr("Could not change the priority (raising it needs rights)") } else { String::new() };
    render(ui, st);
}

fn open_affinity(ui: &MainWindow, st: &mut State) {
    match main_pid(st, ui.get_tab()).and_then(actions::get_affinity) {
        Some(m) => {
            st.cpus.set_vec(m.iter().enumerate().map(|(i, on)| crate::Cpu { label: ss(format!("CPU {i}")), on: *on }).collect::<Vec<_>>());
            ui.set_overlay(2);
        }
        None => {
            st.msg = tr("Could not read the CPU affinity of this process");
            render(ui, st);
        }
    }
}

fn apply_affinity(ui: &MainWindow, st: &mut State) {
    let mask: Vec<bool> = (0..st.cpus.row_count()).filter_map(|i| st.cpus.row_data(i)).map(|c| c.on).collect();
    let pids = selected_pids(st, ui.get_tab());
    st.msg = if !mask.iter().any(|c| *c) {
        tr("Choose at least one CPU")
    } else if pids.is_empty() || pids.iter().any(|p| !still(st, *p)) || pids.iter().filter(|p| !actions::set_affinity(**p, &mask)).count() > 0 {
        tr("Could not change the CPU affinity")
    } else {
        String::new()
    };
    render(ui, st);
}

fn open_folder(ui: &MainWindow, st: &mut State) {
    let dir = main_pid(st, ui.get_tab()).and_then(props::program).and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let opened = dir.is_some_and(|d| match std::process::Command::new("xdg-open").arg(d).spawn() {
        Ok(mut c) => {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
            true
        }
        Err(_) => false,
    });
    st.msg = if opened { String::new() } else { tr("The program folder of this process cannot be opened") };
    render(ui, st);
}

fn copy_command(ui: &MainWindow, st: &mut State) {
    let cmd = main_pid(st, ui.get_tab()).and_then(|p| sample(st, p)).map(|s| s.p.cmd.clone());
    if let Some(cmd) = cmd {
        ui.invoke_copy(ss(cmd));
    }
}

fn open_props(ui: &MainWindow, st: &mut State) {
    let Some(pid) = main_pid(st, ui.get_tab()) else { return };
    let Some(p) = sample(st, pid).map(|s| s.p.clone()) else { return };
    let parent = sample(st, p.ppid).map(|s| format!("{} · PID {}", s.p.name, p.ppid)).unwrap_or_else(|| format!("PID {}", p.ppid));
    let d = props::read(pid);
    let dash = || "—".to_string();
    let rows: [(String, String); 13] = [
        (tr("Name"), p.name.clone()),
        (tr("PID"), pid.to_string()),
        (trc("task manager", "Parent"), parent),
        (tr("User"), st.users.get(&p.uid).cloned().unwrap_or_else(|| p.uid.to_string())),
        (tr("Status"), crate::state_name(p.state)),
        (tr("Priority"), format!("{} (nice {})", level_name(actions::level_of(p.nice)), p.nice)),
        (tr("Threads"), p.threads.to_string()),
        (trc("task manager", "Started"), d.started.map(props::local_time).unwrap_or_else(dash)),
        (trc("task manager", "CPU time"), props::duration(d.cpu_seconds)),
        (trc("task manager", "Memory"), crate::size(p.rss)),
        (trc("task manager", "Program"), d.program.map(|x| x.display().to_string()).unwrap_or_else(dash)),
        (trc("task manager", "Working folder"), d.cwd.map(|x| x.display().to_string()).unwrap_or_else(dash)),
        (tr("Command line"), p.cmd.clone()),
    ];
    ui.set_props(ModelRc::new(VecModel::from(rows.into_iter().map(|(l, v)| Prop { label: ss(l), value: ss(v) }).collect::<Vec<_>>())));
    let (title, files) = match d.files {
        Some((open, files)) => (fill(&tr("Open files ({n} of {m} descriptors)"), &[("n", &files.len()), ("m", &open)]), files),
        None => (tr("Open files: closed to us (another user's process)"), vec![]),
    };
    ui.set_files_title(ss(title));
    ui.set_files(ModelRc::new(VecModel::from(files.into_iter().take(300).map(ss).collect::<Vec<_>>())));
    ui.set_overlay(3);
}

/// builds a menu top to bottom; every entry knows where it sits
#[derive(Default)]
struct Entries {
    items: Vec<MenuItem>,
    y: i32,
}

impl Entries {
    fn push(&mut self, label: String, hint: &str, action: i32, height: i32) -> &mut MenuItem {
        self.items.push(MenuItem { label: ss(label), hint: ss(hint), y: self.y, action, enabled: true, danger: false, checked: false });
        self.y += height;
        self.items.last_mut().expect("just pushed")
    }
    fn item(&mut self, label: String, hint: &str, action: i32) -> &mut MenuItem {
        self.push(label, hint, action, 26)
    }
    fn heading(&mut self, label: String) {
        self.push(label, "", -1, 20);
    }
    fn line(&mut self) {
        self.push(String::new(), "", -1, 7);
    }
    fn levels(&mut self, now: Option<usize>) {
        for i in (0..5).rev() {
            self.item(level_name(i), "", LEVEL + i as i32).checked = now == Some(i);
        }
    }
    fn show(self, ui: &MainWindow, x: f32, y: f32) {
        ui.set_menu_height(self.y + 2);
        ui.set_menu_items(ModelRc::new(VecModel::from(self.items)));
        ui.set_menu_x(x);
        ui.set_menu_y(y);
        ui.set_overlay(1);
    }
}

fn level_now(ui: &MainWindow, st: &State) -> Option<usize> {
    main_pid(st, ui.get_tab()).and_then(|p| sample(st, p)).map(|s| actions::level_of(s.p.nice))
}

fn process_menu(ui: &MainWindow, st: &State, x: f32, y: f32) {
    let pids = selected_pids(st, ui.get_tab());
    if pids.is_empty() {
        return;
    }
    let procs: Vec<_> = pids.iter().filter_map(|p| sample(st, *p)).map(|s| &s.p).collect();
    let mut m = Entries::default();
    m.item(tr("End task"), "Del", END).danger = true;
    m.item(tr("Force quit"), "Shift+Del", FORCE).danger = true;
    m.item(tr("End tree"), "", TREE).danger = true;
    m.line();
    m.item(trc("task manager", "Suspend"), "", SUSPEND).enabled = procs.iter().any(|p| may_suspend(p.pid, &p.name) && !matches!(p.state, 'T' | 't'));
    m.item(trc("task manager", "Resume process"), "", RESUME).enabled = procs.iter().any(|p| matches!(p.state, 'T' | 't'));
    m.line();
    m.heading(tr("Priority"));
    m.levels(level_now(ui, st));
    m.item(tr("Affinity"), "", AFFINITY);
    m.line();
    m.item(trc("task manager", "Open program folder"), "", FOLDER);
    m.item(trc("task manager", "Copy command line"), "Ctrl+C", COPY);
    m.item(trc("task manager", "Properties"), "Enter", PROPS);
    m.show(ui, x, y);
}

fn column_menu(ui: &MainWindow, st: &State, x: f32, y: f32) {
    let details = ui.get_tab() == 2;
    let names: Vec<String> = if details {
        vec![tr("PID"), tr("Status"), tr("User"), tr("Threads"), tr("CPU"), trc("task manager", "Memory"), tr("Disk"), tr("Priority"), "GPU".into(), trc("task manager", "Video memory"), tr("Command line")]
    } else {
        vec![tr("PID"), tr("CPU"), trc("task manager", "Memory"), tr("Disk"), "GPU".into(), trc("task manager", "Video memory")]
    };
    let has_gpu = st.frame.as_ref().is_some_and(|f| !f.gpus.is_empty());
    let shown = saved::shown(&st.saved, details);
    let mut m = Entries::default();
    m.heading(trc("task manager", "Columns"));
    for (i, name) in names.into_iter().enumerate() {
        // the two GPU columns mean nothing without a card
        let gpu = if details { i == 8 || i == 9 } else { i >= 4 };
        if gpu && !has_gpu {
            continue;
        }
        m.item(name, "", COLUMN + i as i32).checked = shown[i];
    }
    m.show(ui, x, y);
}

fn menu_action(ui: &MainWindow, st: &mut State, a: i32) {
    if a >= COLUMN {
        // the menu stays open: several columns are often switched at once
        saved::toggle(ui, st, ui.get_tab() == 2, (a - COLUMN) as usize);
        column_menu(ui, st, ui.get_menu_x(), ui.get_menu_y());
        return;
    }
    ui.set_overlay(0);
    match a {
        END => end::task(ui, st, false),
        FORCE => end::task(ui, st, true),
        TREE => end::tree(ui, st),
        SUSPEND => pause_or_go(ui, st, true),
        RESUME => pause_or_go(ui, st, false),
        AFFINITY => open_affinity(ui, st),
        FOLDER => open_folder(ui, st),
        COPY => copy_command(ui, st),
        PROPS => open_props(ui, st),
        _ => set_level(ui, st, (a - LEVEL) as usize),
    }
}

/// where the next row is after `delta` steps from `now`; rows that cannot be picked are stepped over
fn step(pickable: &[bool], now: Option<usize>, delta: i32) -> Option<usize> {
    let all: Vec<usize> = pickable.iter().enumerate().filter(|(_, p)| **p).map(|(i, _)| i).collect();
    let last = all.len().checked_sub(1)?;
    // with nothing picked the steps start just outside the list, so End still means the last row
    let outside = if delta > 0 { -1 } else { all.len() as i64 };
    let at = now.and_then(|n| all.iter().position(|i| *i == n)).map_or(outside, |at| at as i64);
    Some(all[(at + delta as i64).clamp(0, last as i64) as usize])
}

/// select row `i` of the visible table and scroll to it
fn select_row(ui: &MainWindow, st: &mut State, i: usize) {
    let (y, h) = if ui.get_tab() == 0 {
        let tall = |m: &(u8, u32)| if m.0 == 0 { 34.0 } else { 28.0 };
        st.sel_proc = st.pmeta.get(i).copied();
        (st.pmeta.iter().take(i).map(tall).sum::<f32>(), 28.0)
    } else {
        st.sel_detail = st.dmeta.get(i).copied();
        (i as f32 * 28.0, 28.0)
    };
    st.msg.clear();
    render(ui, st);
    st.reveal += 1;
    ui.set_reveal_y(y);
    ui.set_reveal_h(h);
    ui.set_reveal_seq(st.reveal);
}

fn move_by(ui: &MainWindow, st: &mut State, delta: i32) {
    if ui.get_tab() == 3 {
        return crate::now::walk(ui, st, delta);
    }
    let (pickable, now): (Vec<bool>, Option<usize>) = match ui.get_tab() {
        0 => (st.pmeta.iter().map(|m| m.0 != 0).collect(), st.pmeta.iter().position(|m| Some(*m) == st.sel_proc)),
        2 => (vec![true; st.dmeta.len()], st.dmeta.iter().position(|p| Some(*p) == st.sel_detail)),
        _ => return,
    };
    if let Some(i) = step(&pickable, now, delta) {
        select_row(ui, st, i);
    }
}

/// Left closes a program's row or goes from a process up to its program; Right opens it
fn fold(ui: &MainWindow, st: &mut State, way: i32) {
    if ui.get_tab() != 0 {
        return;
    }
    let Some(at) = st.pmeta.iter().position(|m| Some(*m) == st.sel_proc) else { return };
    let rows: &slint::VecModel<ProcRow> = &st.prows;
    let Some(r) = rows.row_data(at) else { return };
    match st.pmeta[at] {
        (1, root) if way > 0 && r.expandable => {
            st.expanded.insert(root);
            render(ui, st);
        }
        (1, root) if way < 0 => {
            st.expanded.remove(&root);
            render(ui, st);
        }
        (2, _) if way < 0 => {
            if let Some(head) = st.pmeta[..at].iter().rposition(|m| m.0 == 1) {
                select_row(ui, st, head);
            }
        }
        _ => {}
    }
}

/// a right click picks the row (never unpicks it) and opens the menu there
fn row_menu(ui: &MainWindow, st: &mut State, i: i32, x: f32, y: f32) {
    let i = i as usize;
    match ui.get_tab() {
        0 => match st.pmeta.get(i) {
            Some(m) if m.0 != 0 => st.sel_proc = Some(*m),
            _ => return,
        },
        3 if crate::now::pick(st, i) => {}
        3 => return,
        _ => st.sel_detail = st.dmeta.get(i).copied(),
    }
    st.msg.clear();
    render(ui, st);
    process_menu(ui, st, x, y);
}

/// a typed character, not one of the codes Slint uses for the other keys
fn printable(s: &str) -> bool {
    let mut c = s.chars();
    matches!((c.next(), c.next()), (Some(c), None) if !c.is_control() && !c.is_whitespace() && !('\u{e000}'..='\u{f8ff}').contains(&c))
}

pub fn connect(ui: &MainWindow) {
    ui.on_printable(|s| printable(&s));
    ui.on_end_task(on(ui, |ui, st, force: bool| end::task(ui, st, force)));
    ui.on_end_tree(on0(ui, end::tree));
    ui.on_ask_confirmed(on0(ui, end::confirmed));
    ui.on_open_affinity(on0(ui, open_affinity));
    ui.on_aff_apply(on0(ui, apply_affinity));
    ui.on_open_props(on0(ui, open_props));
    ui.on_copy_command(on0(ui, copy_command));
    ui.on_menu_action(on(ui, menu_action));
    ui.on_move(on(ui, move_by));
    ui.on_fold(on(ui, fold));
    ui.on_key_menu(on0(ui, |ui, st| process_menu(ui, st, 240.0, 90.0)));
    let w = ui.as_weak();
    ui.on_proc_menu(move |i, x, y| {
        if let Some(ui) = w.upgrade() {
            crate::with_state(|st| row_menu(&ui, st, i, x, y));
        }
    });
    let w = ui.as_weak();
    ui.on_detail_menu(move |i, x, y| {
        if let Some(ui) = w.upgrade() {
            crate::with_state(|st| row_menu(&ui, st, i, x, y));
        }
    });
    let w = ui.as_weak();
    ui.on_columns_menu(move |x, y| {
        if let Some(ui) = w.upgrade() {
            crate::with_state(|st| column_menu(&ui, st, x, y));
        }
    });
    let w = ui.as_weak();
    ui.on_priority_menu(move |x, y| {
        if let Some(ui) = w.upgrade() {
            crate::with_state(|st| {
                let mut m = Entries::default();
                m.levels(level_now(&ui, st));
                m.show(&ui, x, y);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_steps_over_headings_and_stops_at_the_ends() {
        let rows = [false, true, true, false, true];
        assert_eq!(step(&rows, None, 1), Some(1));
        assert_eq!(step(&rows, None, -1), Some(4));
        assert_eq!(step(&rows, Some(2), 1), Some(4));
        assert_eq!(step(&rows, Some(4), 1), Some(4));
        assert_eq!(step(&rows, Some(4), -100_000), Some(1));
        assert_eq!(step(&rows, None, 100_000), Some(4));
        assert_eq!(step(&rows, None, -100_000), Some(1));
        assert_eq!(step(&[false], None, 1), None);
    }

    #[test]
    fn the_session_itself_is_never_suspended() {
        assert!(!may_suspend(700, "kwin_wayland"));
        assert!(!may_suspend(std::process::id(), "kvarts-taskmgr"));
        assert!(!may_suspend(1, "init"));
        assert!(may_suspend(700, "firefox"));
    }

    #[test]
    fn only_typed_characters_start_a_search() {
        assert!(printable("a") && printable("ы") && printable("7"));
        assert!(!printable(" ") && !printable("\u{f700}") && !printable("\u{1b}") && !printable("\t") && !printable(""));
    }
}
