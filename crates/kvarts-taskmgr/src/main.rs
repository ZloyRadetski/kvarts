//! Kvarts Task Manager. Reads /proc once a second (see `procs`), draws it with the active theme.
use kvarts_config::i18n::{fill, tr, trc};
use kvarts_config::{Store, Themes};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::collections::{HashMap, HashSet, VecDeque};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

slint::include_modules!();

mod act;
mod actions;
mod disks;
mod end;
mod gpu;
mod nets;
mod now;
mod group;
mod icons;
mod perf;
mod procs;
mod props;
mod saved;
mod view;
use procs::{Sample, Sampler};

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

/// bytes as `12.3 MB`
fn size(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else { format!("{v:.1} {}", U[i]) }
}

fn rate(b: f64) -> String {
    if b < 1.0 { "0 B/s".into() } else { format!("{}/s", size(b as u64)) }
}

fn percent(p: f64) -> String {
    if p < 0.05 { "0%".into() } else { format!("{p:.1}%") }
}

/// one row's worth of numbers: a process, or a whole group added up
#[derive(Clone)]
struct Item {
    pid: u32,
    name: String,
    state: char,
    nice: i32,
    user: String,
    threads: u32,
    cpu: f64,
    rss: u64,
    disk: Option<f64>,
    /// load and video memory on the graphics cards
    gpu: gpu::Use,
    cmd: String,
}

impl Item {
    fn of(s: &Sample, users: &HashMap<u32, String>, gpu: &HashMap<u32, gpu::Use>) -> Item {
        Item {
            pid: s.p.pid,
            name: s.p.name.clone(),
            state: s.p.state,
            nice: s.p.nice,
            user: users.get(&s.p.uid).cloned().unwrap_or_else(|| s.p.uid.to_string()),
            threads: s.p.threads,
            cpu: s.cpu,
            rss: s.p.rss,
            disk: s.disk,
            gpu: gpu.get(&s.p.pid).copied().unwrap_or_default(),
            cmd: s.p.cmd.clone(),
        }
    }

    /// the group's own row: the root's identity, everyone's load
    fn group(g: &group::Group, samples: &[Sample], users: &HashMap<u32, String>, gpu: &HashMap<u32, gpu::Use>) -> Item {
        let mut it = Item::of(&samples[g.members[0]], users, gpu);
        it.pid = g.root;
        if g.root == group::KERNEL {
            it.name = tr("Kernel threads");
        }
        let all = g.members.iter().map(|&i| &samples[i]);
        it.cpu = all.clone().map(|s| s.cpu).sum();
        it.rss = all.clone().map(|s| s.p.rss).sum();
        it.threads = all.clone().map(|s| s.p.threads).sum();
        it.disk = all.clone().filter_map(|s| s.disk).reduce(|a, b| a + b);
        let uses = all.clone().filter_map(|s| gpu.get(&s.p.pid));
        it.gpu = gpu::Use { usage: uses.clone().map(|u| u.usage).sum::<f64>().min(100.0), mem: uses.map(|u| u.mem).sum() };
        if g.members.len() > 1 {
            it.name = format!("{} ({})", it.name, g.members.len());
            it.cmd = String::new();
        }
        it
    }
}

/// `col` numbers the Details columns: name, pid, status, user, threads, cpu, memory, disk, command,
/// 9 priority, 10 GPU, 11 video memory
fn sort_items(v: &mut [Item], col: i32, desc: bool) {
    use std::cmp::Ordering::Equal;
    v.sort_by(|a, b| {
        let o = match col {
            0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            1 => a.pid.cmp(&b.pid),
            2 => a.state.cmp(&b.state),
            3 => a.user.cmp(&b.user),
            4 => a.threads.cmp(&b.threads),
            5 => a.cpu.partial_cmp(&b.cpu).unwrap_or(Equal),
            6 => a.rss.cmp(&b.rss),
            7 => a.disk.unwrap_or(-1.0).partial_cmp(&b.disk.unwrap_or(-1.0)).unwrap_or(Equal),
            // 9: priority; a higher level means a lower nice
            9 => b.nice.cmp(&a.nice),
            10 => a.gpu.usage.total_cmp(&b.gpu.usage),
            11 => a.gpu.mem.cmp(&b.gpu.mem),
            _ => a.cmd.cmp(&b.cmd),
        };
        let o = o.then(a.pid.cmp(&b.pid));
        if desc { o.reverse() } else { o }
    });
}

/// Processes tab column -> Details column
const PCOL: [i32; 7] = [0, 1, 5, 6, 7, 10, 11];

/// the search box: part of the name or the command line, or the start of the PID
fn matches(query: &str, name: &str, cmd: &str, pid: u32) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || name.to_lowercase().contains(&q) || cmd.to_lowercase().contains(&q) || pid.to_string().starts_with(&q)
}

fn state_name(c: char) -> String {
    match c {
        'R' => tr("Running"),
        'S' | 'I' => tr("Sleeping"),
        'D' => tr("Waiting for disk"),
        'T' | 't' => tr("Stopped"),
        'Z' => tr("Zombie"),
        _ => c.to_string(),
    }
}

fn level_name(i: usize) -> String {
    [tr("Low"), tr("Below normal"), tr("Normal"), tr("Above normal"), tr("High")][i].clone()
}

fn row(it: &Item, kind: i32, expandable: bool, expanded: bool, sel: bool, with_pid: bool) -> ProcRow {
    ProcRow {
        kind,
        expandable,
        expanded,
        sel,
        pid: ss(if with_pid { it.pid.to_string() } else { String::new() }),
        name: ss(&it.name),
        state: ss(state_name(it.state)),
        prio: ss(level_name(actions::level_of(it.nice))),
        user: ss(&it.user),
        threads: ss(it.threads.to_string()),
        cpu: ss(percent(it.cpu)),
        mem: ss(size(it.rss)),
        disk: ss(it.disk.map(rate).unwrap_or_else(|| "—".into())),
        // a script passed as an argument holds line breaks: a row has one line
        cmd: ss(it.cmd.replace(['\n', '\r', '\t'], " ")),
        heat: (it.cpu / 25.0).clamp(0.0, 1.0) as f32,
        gpu: ss(percent(it.gpu.usage)),
        vram: ss(if it.gpu.mem > 0 { size(it.gpu.mem) } else { "0".into() }),
        icon: Default::default(),
        has_icon: false,
    }
}

/// the row with the picture of `path`, loading it the first time
fn with_icon(mut r: ProcRow, images: &mut HashMap<String, Option<slint::Image>>, path: Option<&String>) -> ProcRow {
    if let Some(p) = path {
        let img = images.entry(p.clone()).or_insert_with(|| slint::Image::load_from_path(std::path::Path::new(p)).ok());
        if let Some(img) = img {
            r.icon = img.clone();
            r.has_icon = true;
        }
    }
    r
}

/// what the worker thread hands to the window once a second
struct Frame {
    samples: Vec<Sample>,
    windows: HashSet<u32>,
    /// pid -> icon file
    icons: HashMap<u32, String>,
    snap: perf::Snap,
    nics: Vec<nets::Nic>,
    gpus: Vec<gpu::Gpu>,
    gpu_procs: HashMap<u32, gpu::Use>,
    /// pid -> what is known of the program behind its window
    programs: HashMap<u32, now::Known>,
    /// rates since the previous frame; `None` for the very first one
    point: Option<perf::Point>,
}

struct State {
    users: HashMap<u32, String>,
    stat: perf::Static,
    frame: Option<Frame>,
    hist: VecDeque<perf::Point>,
    dsort: (i32, bool),
    psort: (i32, bool),
    expanded: HashSet<u32>,
    /// Processes tab: (1, group root) or (2, pid of a member)
    sel_proc: Option<(u8, u32)>,
    sel_detail: Option<u32>,
    perf_sel: Sel,
    ctl: Arc<Ctl>,
    /// how much of the history the graphs show
    window_s: u64,
    /// what each tile of the Performance tab stands for
    tmeta: Vec<Sel>,
    query: String,
    pmeta: Vec<(u8, u32)>,
    dmeta: Vec<u32>,
    msg: String,
    /// what the open question is about
    ask: Option<end::Ask>,
    /// a password window for ending processes is open
    admin_busy: bool,
    /// icon file -> loaded picture (`None`: could not be read); decoding is done once, on this thread
    images: HashMap<String, Option<slint::Image>>,
    /// what is in the state file now, so it is written only when something changes
    saved: saved::Saved,
    reveal: i32,
    cpus: Rc<VecModel<Cpu>>,
    drows: Rc<VecModel<ProcRow>>,
    prows: Rc<VecModel<ProcRow>>,
    tiles: Rc<VecModel<Tile>>,
    stats: Rc<VecModel<Stat>>,
    minis: Rc<VecModel<Mini>>,
    parts: Rc<VecModel<Volume>>,
    segs: Rc<VecModel<Seg>>,
    now: now::Now,
    blocks: Rc<VecModel<Block>>,
    marks: Rc<VecModel<Mark>>,
}

/// the chosen tile; a disk is named so that plugging another one in does not move the choice
#[derive(Clone, PartialEq)]
enum Sel {
    Cpu,
    Mem,
    Disk(String),
    Net(String),
    Gpu(usize),
}

/// history is kept this long, whatever part of it is shown
const KEEP_MS: u64 = 300_000;

/// what the window asks of the worker thread
struct Ctl {
    interval_ms: AtomicU64,
    paused: AtomicBool,
}

thread_local! {
    static ST: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    ST.with(|s| s.borrow_mut().as_mut().map(f))
}

fn render_details(st: &mut State) {
    let Some(f) = &st.frame else { return };
    let mut v: Vec<Item> = f.samples.iter().filter(|s| matches(&st.query, &s.p.name, &s.p.cmd, s.p.pid)).map(|s| Item::of(s, &st.users, &f.gpu_procs)).collect();
    sort_items(&mut v, st.dsort.0, st.dsort.1);
    st.dmeta = v.iter().map(|i| i.pid).collect();
    let rows: Vec<ProcRow> = v.iter().map(|i| with_icon(row(i, 2, false, false, st.sel_detail == Some(i.pid), true), &mut st.images, f.icons.get(&i.pid))).collect();
    st.drows.set_vec(rows);
}

fn render_procs(st: &mut State) {
    let Some(f) = &st.frame else { return };
    let groups = group::build(&f.samples, &f.windows);
    let (col, desc) = (PCOL[st.psort.0 as usize], st.psort.1);
    let mut rows = vec![];
    let mut meta = vec![];
    for (is_app, title) in [(true, tr("Apps")), (false, tr("Background processes"))] {
        // a program is found by any of its processes
        let found = |g: &group::Group| g.members.iter().any(|&i| matches(&st.query, &f.samples[i].p.name, &f.samples[i].p.cmd, f.samples[i].p.pid));
        let mut items: Vec<(Item, &group::Group)> = groups.iter().filter(|g| g.app == is_app && found(g)).map(|g| (Item::group(g, &f.samples, &st.users, &f.gpu_procs), g)).collect();
        if items.is_empty() {
            continue;
        }
        let rank: HashMap<u32, usize> = {
            let mut only: Vec<Item> = items.iter().map(|(i, _)| i.clone()).collect();
            sort_items(&mut only, col, desc);
            only.iter().enumerate().map(|(idx, i)| (i.pid, idx)).collect()
        };
        items.sort_by_key(|(i, _)| rank.get(&i.pid).copied().unwrap_or(usize::MAX));
        let head = Item { name: fill(&tr("{title} ({n})"), &[("title", &title), ("n", &items.len())]), pid: 0, state: ' ', nice: 0, user: String::new(), threads: 0, cpu: 0.0, rss: 0, disk: None, gpu: Default::default(), cmd: String::new() };
        let mut r = row(&head, 0, false, false, false, false);
        r.cpu = ss("");
        r.mem = ss("");
        r.disk = ss("");
        r.gpu = ss("");
        r.vram = ss("");
        rows.push(r);
        meta.push((0u8, 0u32));
        for (it, g) in items {
            let many = g.members.len() > 1;
            let open = many && st.expanded.contains(&g.root);
            let own = std::iter::once(g.root).chain(g.members.iter().map(|&i| f.samples[i].p.pid)).find_map(|p| f.icons.get(&p));
            rows.push(with_icon(row(&it, 1, many, open, st.sel_proc == Some((1, g.root)), !many), &mut st.images, own));
            meta.push((1, g.root));
            if open {
                let mut kids: Vec<Item> = g.members.iter().map(|&i| Item::of(&f.samples[i], &st.users, &f.gpu_procs)).collect();
                sort_items(&mut kids, col, desc);
                for k in kids {
                    rows.push(with_icon(row(&k, 2, false, false, st.sel_proc == Some((2, k.pid)), true), &mut st.images, f.icons.get(&k.pid)));
                    meta.push((2, k.pid));
                }
            }
        }
    }
    st.pmeta = meta;
    st.prows.set_vec(rows);
}

fn picked_name(st: &State, tab: i32) -> Option<String> {
    let (meta, rows) = match tab {
        0 => (st.sel_proc?, &st.prows),
        3 => return st.now.name(),
        _ => ((2, st.sel_detail?), &st.drows),
    };
    use slint::Model;
    let i = if tab == 0 { st.pmeta.iter().position(|m| *m == meta)? } else { st.dmeta.iter().position(|p| *p == meta.1)? };
    let r = rows.row_data(i)?;
    Some(if r.pid.is_empty() { r.name.to_string() } else { format!("{}  ·  PID {}", r.name, r.pid) })
}

fn render(ui: &MainWindow, st: &mut State) {
    ui.set_has_gpu(st.frame.as_ref().is_some_and(|f| !f.gpus.is_empty()));
    match ui.get_tab() {
        0 => render_procs(st),
        1 => view::render_perf(ui, st),
        3 => now::render_now(ui, st),
        _ => render_details(st),
    }
    let sel = picked_name(st, ui.get_tab());
    ui.set_can_end(sel.is_some() && ui.get_tab() != 1);
    ui.set_picked(ss(sel.unwrap_or_default()));
    ui.set_msg(ss(&st.msg));
    ui.set_sort_col(st.dsort.0);
    ui.set_sort_desc(st.dsort.1);
    ui.set_psort_col(st.psort.0);
    ui.set_psort_desc(st.psort.1);
    if let Some(f) = &st.frame {
        let cpu = st.hist.back().map(|p| p.cpu).unwrap_or(0.0);
        let (total, used) = (f.snap.mem_total, f.snap.mem_total.saturating_sub(f.snap.mem_avail));
        let pct = if total > 0 { used as f64 / total as f64 * 100.0 } else { 0.0 };
        let mut status = fill(
            &tr("{n} processes   ·   CPU {cpu}   ·   Memory {mem} of {total} ({pct}%)"),
            &[("n", &f.samples.len()), ("cpu", &percent(cpu)), ("mem", &size(used)), ("total", &size(total)), ("pct", &format!("{pct:.0}"))],
        );
        for g in &f.gpus {
            status += &format!("   ·   GPU {}%", g.usage.unwrap_or(0));
        }
        if st.ctl.paused.load(Ordering::Relaxed) {
            status += &format!("   ·   {}", trc("task manager", "Paused"));
        }
        ui.global::<Tr>().set_status(ss(status));
    }
    saved::keep(ui, st);
}

fn on_frame(ui: &MainWindow, frame: Frame) {
    with_state(|st| {
        if let Some(p) = &frame.point {
            st.hist.push_back(p.clone());
            let keep = (KEEP_MS / st.ctl.interval_ms.load(Ordering::Relaxed)) as usize;
            while st.hist.len() > keep {
                st.hist.pop_front();
            }
        }
        st.now.remember(&frame);
        st.frame = Some(frame);
        render(ui, st);
    });
}

/// the pids that own a real window, what each window says about its icon, and whether every window of
/// this program is minimised (Wayland never tells a client that, only the window manager knows)
fn window_info() -> (HashSet<u32>, HashMap<u32, icons::WinInfo>, HashMap<u32, String>, bool) {
    match kvarts_ipc::blocking::snapshot::<kvarts_proto::Event>("wm", Duration::from_millis(300)) {
        Some(kvarts_proto::Event::Snapshot { windows, .. }) => {
            let me = std::process::id();
            let mut own = windows.iter().filter(|w| w.pid == me).peekable();
            let hidden = own.peek().is_some() && own.all(|w| w.minimized);
            let real = windows.iter().filter(|w| !w.skip_taskbar && w.pid > 0).map(|w| w.pid).collect();
            // the first window of each program, to bring it to the front
            let mut ids = HashMap::new();
            for w in windows.iter().filter(|w| !w.skip_taskbar && w.pid > 0) {
                ids.entry(w.pid).or_insert_with(|| w.id.clone());
            }
            let info = windows.into_iter().filter(|w| w.pid > 0).map(|w| (w.pid, icons::WinInfo { app: w.app, icon: w.icon })).collect();
            (real, info, ids, hidden)
        }
        _ => (HashSet::new(), HashMap::new(), HashMap::new(), false),
    }
}

fn spawn_worker(weak: slint::Weak<MainWindow>, ctl: Arc<Ctl>) {
    std::thread::spawn(move || {
        let mut sampler = Sampler::default();
        let mut reader = procs::Reader::default();
        // Defer .desktop/icon catalog and NVML initialization until after Frame 1 is displayed
        // so the window populates with processes, CPU, and RAM in <50 ms.
        let mut icons: Option<icons::Icons> = None;
        let mut cards: Option<gpu::Nvml> = None;
        let mut names: Option<now::Programs> = None;
        let mut initialized = false;
        let mut prev: Option<(perf::Snap, Instant)> = None;
        // a minimised window needs no new numbers: nothing is read from /proc until it is shown again
        let mut hidden = false;
        loop {
            if ctl.paused.load(Ordering::Relaxed) {
                // the rates after a pause start over, so the gap is not averaged into the first point
                prev = None;
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            if hidden {
                std::thread::sleep(Duration::from_secs(3));
                hidden = window_info().3;
                if hidden {
                    continue;
                }
                prev = None;
            }
            let now = Instant::now();
            let procs = reader.read_all();
            let snap = perf::read();
            let (samples, _) = sampler.feed(procs, snap.cpu_total, now);
            let (gpus, gpu_procs) = cards.as_mut().map(|c| c.read()).unwrap_or_default();
            let point = prev.as_ref().map(|(p, t)| perf::point(p, &snap, &gpus, now.duration_since(*t).as_secs_f64()));
            prev = Some((snap.clone(), now));
            let (windows, info, ids, now_hidden) = window_info();
            let programs = names.as_ref().map(|n| ids.iter().map(|(pid, id)| (*pid, n.known(info.get(pid).map_or("", |i| &i.app), id))).collect()).unwrap_or_default();
            hidden = now_hidden;
            let frame_icons = icons.as_mut().map(|ic| ic.for_frame(&samples, &info)).unwrap_or_default();
            let nics = nets::read_all(snap.nets.iter().map(|n| n.0.as_str()));
            let frame = Frame { samples, windows, icons: frame_icons, snap, nics, gpus, gpu_procs, programs, point };
            if weak.upgrade_in_event_loop(move |ui| on_frame(&ui, frame)).is_err() {
                break;
            }
            if !initialized {
                initialized = true;
                icons = Some(icons::Icons::new());
                names = Some(now::Programs::load());
                cards = gpu::Nvml::open();
                continue;
            }
            // in small steps, so that a new interval or a pause takes hold at once
            let interval = ctl.interval_ms.load(Ordering::Relaxed);
            let mut waited = 0;
            while waited < interval && ctl.interval_ms.load(Ordering::Relaxed) == interval && !ctl.paused.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
                waited += 100;
            }
        }
    });
}

/// the choices under the tiles of the Performance tab
const INTERVALS: [u64; 4] = [500, 1000, 2000, 5000];
const WINDOWS: [u64; 2] = [60, 300];

// every click changes the state and redraws the visible tab from the last frame
fn on<A>(ui: &MainWindow, f: impl Fn(&MainWindow, &mut State, A) + 'static) -> impl Fn(A) + 'static {
    let w = ui.as_weak();
    move |a| {
        if let Some(ui) = w.upgrade() {
            with_state(|st| {
                f(&ui, st, a);
            });
        }
    }
}
fn on0(ui: &MainWindow, f: impl Fn(&MainWindow, &mut State) + 'static) -> impl Fn() + 'static {
    let h = on(ui, move |ui, st, _: ()| f(ui, st));
    move || h(())
}

fn apply_theme(ui: &MainWindow) {
    let store = Store::load();
    let themes = Themes::load();
    let theme = themes.resolve(&store);
    kvarts_ui::apply_look!(ui, theme, themes.style_with(&|k| store.get(k), &theme), |k: &str| store.get(k));
}

fn apply_strings(ui: &MainWindow) {
    let t = ui.global::<Tr>();
    t.set_tab_now(ss(trc("task manager", "Now")));
    t.set_by_mem(ss(trc("task manager", "By memory")));
    t.set_by_cpu(ss(trc("task manager", "By load")));
    t.set_free(ss(trc("task manager", "Free")));
    t.set_now_end(ss(trc("task manager", "Now")));
    t.set_now_hint(ss(tr("Choose a program, or drag the line to go back in time")));
    t.set_to_now(ss(tr("Back to now")));
    t.set_open_again(ss(tr("Open again")));
    t.set_show_window(ss(tr("Show window")));
    t.set_freeze(ss(tr("Freeze")));
    t.set_unfreeze(ss(tr("Unfreeze")));
    t.set_tab_processes(ss(tr("Processes")));
    t.set_tab_performance(ss(tr("Performance")));
    t.set_tab_details(ss(trc("task manager", "Details")));
    t.set_c_name(ss(tr("Name")));
    t.set_c_pid(ss(tr("PID")));
    t.set_c_state(ss(tr("Status")));
    t.set_c_user(ss(tr("User")));
    t.set_c_threads(ss(tr("Threads")));
    t.set_c_cpu(ss(tr("CPU")));
    t.set_c_mem(ss(trc("task manager", "Memory")));
    t.set_c_disk(ss(tr("Disk")));
    t.set_c_vram(ss(trc("task manager", "Video memory")));
    t.set_search(ss(tr("Search")));
    t.set_c_cmd(ss(tr("Command line")));
    t.set_end_task(ss(tr("End task")));
    t.set_force(ss(tr("Force quit")));
    t.set_nothing(ss(tr("Select a process")));
    t.set_c_prio(ss(tr("Priority")));
    t.set_btn_priority(ss(tr("Priority")));
    t.set_btn_affinity(ss(tr("Affinity")));
    t.set_btn_tree(ss(tr("End tree")));
    t.set_aff_all(ss(tr("All")));
    t.set_aff_apply(ss(tr("Apply")));
    t.set_cancel(ss(tr("Cancel")));
    t.set_close(ss(trc("task manager", "Close")));
    ui.set_wtitle(ss(tr("Task Manager")));
    let strings = |v: Vec<String>| ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    ui.set_intervals(strings(INTERVALS.iter().map(|ms| fill(&tr("{n} s"), &[("n", &(*ms as f64 / 1000.0))])).collect()));
    ui.set_windows(strings(WINDOWS.iter().map(|s| fill(&trc("task manager", "{n} min"), &[("n", &(s / 60))])).collect()));
    t.set_pause(ss(trc("task manager", "Pause")));
    t.set_resume(ss(trc("task manager", "Resume")));
}

fn main() -> anyhow::Result<()> {
    let store = Store::load();
    let lang = kvarts_config::i18n::ui_lang(store.get("locale.lang").as_ref().and_then(|v| v.as_str()));
    kvarts_config::i18n::set_lang(&lang);
    let ui = MainWindow::new()?;
    apply_theme(&ui);
    apply_strings(&ui);

    let saved = saved::load();
    let st = State {
        users: procs::parse_passwd(&std::fs::read_to_string("/etc/passwd").unwrap_or_default()),
        stat: perf::read_static(),
        frame: None,
        hist: VecDeque::new(),
        dsort: saved.dsort,
        psort: saved.psort,
        expanded: HashSet::new(),
        sel_proc: None,
        sel_detail: None,
        perf_sel: Sel::Cpu,
        ctl: Arc::new(Ctl { interval_ms: AtomicU64::new(saved.interval_ms), paused: AtomicBool::new(false) }),
        window_s: saved.window_s,
        tmeta: vec![],
        query: String::new(),
        pmeta: vec![],
        dmeta: vec![],
        msg: String::new(),
        ask: None,
        admin_busy: false,
        images: HashMap::new(),
        saved: saved.clone(),
        reveal: 0,
        cpus: Rc::new(VecModel::default()),
        drows: Rc::new(VecModel::default()),
        prows: Rc::new(VecModel::default()),
        tiles: Rc::new(VecModel::default()),
        stats: Rc::new(VecModel::default()),
        minis: Rc::new(VecModel::default()),
        parts: Rc::new(VecModel::default()),
        segs: Rc::new(VecModel::default()),
        now: now::Now::default(),
        blocks: Rc::new(VecModel::default()),
        marks: Rc::new(VecModel::default()),
    };
    let ctl = st.ctl.clone();
    ui.set_rows(ModelRc::from(st.drows.clone()));
    ui.set_prows(ModelRc::from(st.prows.clone()));
    ui.set_tiles(ModelRc::from(st.tiles.clone()));
    ui.set_stats(ModelRc::from(st.stats.clone()));
    ui.set_cpus(ModelRc::from(st.cpus.clone()));
    ui.set_minis(ModelRc::from(st.minis.clone()));
    ui.set_parts(ModelRc::from(st.parts.clone()));
    ui.set_segs(ModelRc::from(st.segs.clone()));
    ui.global::<Page>().set_blocks(ModelRc::from(st.blocks.clone()));
    ui.global::<Page>().set_marks(ModelRc::from(st.marks.clone()));
    saved::restore(&ui, &saved);
    ST.with(|s| *s.borrow_mut() = Some(st));

    ui.on_tab_clicked(on(&ui, |ui, st, t: i32| {
        ui.set_tab(t);
        st.msg.clear();
        render(ui, st);
    }));
    // a second click on the same column flips it; numbers start with the biggest
    ui.on_sort(on(&ui, |ui, st, col: i32| {
        st.dsort = if st.dsort.0 == col { (col, !st.dsort.1) } else { (col, matches!(col, 4..=7 | 10 | 11)) };
        render(ui, st);
    }));
    ui.on_psort(on(&ui, |ui, st, col: i32| {
        st.psort = if st.psort.0 == col { (col, !st.psort.1) } else { (col, col >= 2) };
        render(ui, st);
    }));
    ui.on_proc_click(on(&ui, |ui, st, i: i32| {
        if let Some(m) = st.pmeta.get(i as usize).copied().filter(|m| m.0 != 0) {
            st.sel_proc = if st.sel_proc == Some(m) { None } else { Some(m) };
            st.msg.clear();
            render(ui, st);
        }
    }));
    ui.on_proc_toggle(on(&ui, |ui, st, i: i32| {
        if let Some((1, root)) = st.pmeta.get(i as usize).copied() {
            if !st.expanded.remove(&root) {
                st.expanded.insert(root);
            }
            render(ui, st);
        }
    }));
    ui.on_detail_click(on(&ui, |ui, st, i: i32| {
        if let Some(pid) = st.dmeta.get(i as usize).copied() {
            st.sel_detail = if st.sel_detail == Some(pid) { None } else { Some(pid) };
            st.msg.clear();
            render(ui, st);
        }
    }));
    ui.on_tile_click(on(&ui, |ui, st, i: i32| {
        if let Some(sel) = st.tmeta.get(i as usize) {
            st.perf_sel = sel.clone();
            render(ui, st);
        }
    }));
    ui.on_interval_clicked(on(&ui, |ui, st, i: i32| {
        if let Some(ms) = INTERVALS.get(i as usize) {
            // the points kept so far are spaced differently: the graphs start over
            if st.ctl.interval_ms.swap(*ms, Ordering::Relaxed) != *ms {
                st.hist.clear();
            }
            ui.set_interval(i);
            render(ui, st);
        }
    }));
    ui.on_window_clicked(on(&ui, |ui, st, i: i32| {
        if let Some(s) = WINDOWS.get(i as usize) {
            st.window_s = *s;
            ui.set_window_choice(i);
            render(ui, st);
        }
    }));
    ui.on_pause_clicked(on0(&ui, |ui, st| {
        let paused = !st.ctl.paused.load(Ordering::Relaxed);
        st.ctl.paused.store(paused, Ordering::Relaxed);
        ui.set_paused(paused);
        render(ui, st);
    }));
    ui.on_search_edited(on(&ui, |ui, st, q: SharedString| {
        st.query = q.to_string();
        st.msg.clear();
        render(ui, st);
    }));
    act::connect(&ui);
    now::connect(&ui);
    ui.on_aff_toggle(on(&ui, |_, st, i: i32| {
        use slint::Model;
        if let Some(mut c) = st.cpus.row_data(i as usize) {
            c.on = !c.on;
            st.cpus.set_row_data(i as usize, c);
        }
    }));
    ui.on_aff_all(on0(&ui, |_, st| {
        use slint::Model;
        for i in 0..st.cpus.row_count() {
            if let Some(mut c) = st.cpus.row_data(i) {
                c.on = true;
                st.cpus.set_row_data(i, c);
            }
        }
    }));
    // `kvarts-taskmgr performance` opens on that tab, `performance gpu` or `performance sda` on that tile
    match std::env::args().nth(1).as_deref() {
        Some("performance") => ui.set_tab(1),
        Some("details") => ui.set_tab(2),
        Some("processes") => ui.set_tab(0),
        Some("now") => ui.set_tab(3),
        _ => {}
    }
    if let Some(tile) = std::env::args().nth(2) {
        with_state(|st| {
            st.perf_sel = match tile.as_str() {
                "memory" => Sel::Mem,
                // the first card there is
                "network" => Sel::Net(String::new()),
                "gpu" => Sel::Gpu(0),
                "cpu" => Sel::Cpu,
                net if std::path::Path::new("/sys/class/net").join(net).exists() => Sel::Net(net.to_string()),
                disk => Sel::Disk(disk.to_string()),
            }
        });
    }
    spawn_worker(ui.as_weak(), ctl);
    ui.run()?;
    with_state(|st| saved::keep(&ui, st));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn search_looks_at_name_command_and_pid() {
        assert!(matches(" FIRE ", "firefox", "", 1));
        assert!(matches("profile", "x", "app --Profile=a", 1));
        assert!(matches("42", "x", "", 4210));
        assert!(!matches("21", "x", "", 4210));
        assert!(matches("", "x", "", 1));
    }
}
