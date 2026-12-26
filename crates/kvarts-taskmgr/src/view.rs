//! The Performance tab: the tiles on the left and what the chosen one shows.
use crate::{disks, fill, gpu, nets, percent, perf, rate, size, ss, tr, trc, MainWindow, Mini, Sel, Seg, Stat, State, Tile, Volume};
use slint::SharedString;
use std::collections::VecDeque;

fn uptime(secs: f64) -> String {
    let s = secs as u64;
    let (d, h, m, sec) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    if d > 0 { format!("{d}:{h:02}:{m:02}:{sec:02}") } else { format!("{h}:{m:02}:{sec:02}") }
}

fn st_item(label: String, value: String) -> Stat {
    Stat { label: ss(label), value: ss(value) }
}

fn or_dash(v: Option<String>) -> String {
    v.filter(|v| !v.is_empty()).unwrap_or_else(|| "—".into())
}

/// what the right side of the tab shows
#[derive(Default)]
struct View {
    title: String,
    model: String,
    big: String,
    big2: String,
    legend: String,
    legend2: String,
    top: String,
    area: String,
    line1: String,
    line2: String,
    stats: Vec<Stat>,
    minis: Vec<Mini>,
    mini_cols: usize,
    parts: Vec<Volume>,
    segs: Vec<Seg>,
}

/// the part of the history that the graphs show
struct Window<'a> {
    points: Vec<&'a perf::Point>,
    slots: usize,
}

impl Window<'_> {
    fn new(hist: &VecDeque<perf::Point>, slots: usize) -> Window<'_> {
        Window { points: hist.iter().skip(hist.len().saturating_sub(slots)).collect(), slots }
    }

    fn series(&self, pick: impl Fn(&perf::Point) -> f64) -> Vec<f64> {
        self.points.iter().map(|p| pick(p)).collect()
    }

    fn spark(&self, v: &[f64], max: f64) -> SharedString {
        ss(perf::path(v, max, self.slots, 100.0, 30.0, false))
    }

    fn graph(&self, v: &[f64], max: f64, close: bool) -> String {
        perf::path(v, max, self.slots, 600.0, 200.0, close)
    }

    fn mini(&self, title: String, value: String, v: &[f64]) -> Mini {
        Mini { title: ss(title), value: ss(value), area: ss(self.graph(v, 100.0, true)), line: ss(self.graph(v, 100.0, false)) }
    }
}

fn peak(a: &[f64], b: &[f64]) -> f64 {
    a.iter().chain(b).cloned().fold(0.0, f64::max)
}

fn disk(p: &perf::Point, dev: &str) -> disks::Rate {
    p.disks.iter().find(|d| d.dev == dev).cloned().unwrap_or_default()
}

fn net(p: &perf::Point, name: &str) -> (f64, f64) {
    p.nets.iter().find(|n| n.0 == name).map(|n| (n.1, n.2)).unwrap_or_default()
}

fn nic_title(n: &nets::Nic) -> String {
    format!("{} ({})", if n.wifi { "Wi-Fi" } else { "Ethernet" }, n.name)
}

fn volume(p: &disks::Part) -> Volume {
    let mut what = vec![];
    if !p.fs.is_empty() {
        what.push(p.fs.clone());
    }
    if !p.label.is_empty() {
        what.push(p.label.clone());
    }
    what.push(match () {
        _ if p.swap => tr("Swap"),
        _ if p.mounts.is_empty() => tr("Not mounted"),
        // a btrfs volume is often mounted in many places: the shortest says the most
        _ if p.mounts.len() > 1 => format!("{}  (+{})", p.mounts[0], p.mounts.len() - 1),
        _ => p.mounts[0].clone(),
    });
    let (room, frac) = match p.usage {
        Some((used, total)) => (format!("{} / {}", size(used), size(total)), used as f32 / total.max(1) as f32),
        None => (size(p.size), -1.0),
    };
    Volume { name: ss(&p.name), info: ss(what.join("  ·  ")), room: ss(room), frac }
}

/// how many graphs of single processors go in a row: two rows as long as they stay readable
fn columns(n: usize) -> usize {
    if n <= 8 { n } else { n.div_ceil(2).clamp(8, 16) }
}

fn cpu_view(st: &State, w: &Window, last: &perf::Point, ghz: &str) -> View {
    let Some(f) = &st.frame else { return View::default() };
    let cpu = w.series(|p| p.cpu);
    let hybrid = !st.stat.p_cpus.is_empty();
    let minis: Vec<Mini> = last
        .cores
        .iter()
        .map(|&(n, load)| {
            let kind = match () {
                _ if !hybrid => "",
                _ if st.stat.e_cpus.contains(&n) => "E",
                _ => "P",
            };
            let series = w.series(|p| p.cores.iter().find(|c| c.0 == n).map(|c| c.1).unwrap_or(0.0));
            w.mini(format!("{kind}{n}"), format!("{load:.0}%"), &series)
        })
        .collect();
    let mut stats = vec![
        st_item(tr("Processes"), f.samples.len().to_string()),
        st_item(tr("Threads"), f.samples.iter().map(|s| s.p.threads as u64).sum::<u64>().to_string()),
        st_item(tr("Uptime"), uptime(f.snap.uptime)),
        st_item(tr("Cores"), st.stat.cores.to_string()),
        st_item(tr("Logical processors"), st.stat.threads.to_string()),
    ];
    if hybrid {
        stats.push(st_item("P / E".into(), format!("{} / {}", st.stat.p_cpus.len(), st.stat.e_cpus.len())));
    }
    if let Some(t) = f.snap.cpu_temp {
        stats.push(st_item(tr("Temperature"), format!("{t:.0} °C")));
    }
    View {
        title: tr("CPU"),
        model: st.stat.cpu_model.clone(),
        big: percent(last.cpu),
        big2: ghz.to_string(),
        legend: tr("Utilization"),
        legend2: tr("Speed"),
        top: "100%".into(),
        area: w.graph(&cpu, 100.0, true),
        line1: w.graph(&cpu, 100.0, false),
        stats,
        mini_cols: columns(minis.len()),
        minis,
        ..Default::default()
    }
}

fn mem_view(snap: &perf::Snap, w: &Window, last: &perf::Point) -> View {
    let mem = w.series(|p| p.mem);
    let total = snap.mem_total;
    let used = total.saturating_sub(snap.mem_avail);
    let free = snap.mem_free.min(total - used);
    let cache = total - used - free;
    let mut at = 0.0;
    let segs = [(trc("task manager", "In use"), used), (trc("task manager", "Cache"), cache), (trc("task manager", "Free"), free)]
        .into_iter()
        .map(|(name, bytes)| {
            let frac = bytes as f32 / total.max(1) as f32;
            let seg = Seg { name: ss(name), value: ss(size(bytes)), start: at, frac };
            at += frac;
            seg
        })
        .collect();
    let mut stats = vec![
        st_item(tr("Utilization"), format!("{:.0}%", last.mem)),
        st_item(tr("Cached"), size(snap.cached)),
        st_item(tr("Swap"), format!("{} / {}", size(snap.swap_total.saturating_sub(snap.swap_free)), size(snap.swap_total))),
    ];
    let (stored, taken) = snap.zram;
    if stored > 0 {
        stats.push(st_item("zram".into(), format!("{} → {}", size(stored), size(taken))));
    }
    View {
        title: trc("task manager", "Memory"),
        model: size(total),
        big: size(used),
        big2: size(snap.mem_avail),
        legend: tr("In use"),
        legend2: tr("Available"),
        top: size(total),
        area: w.graph(&mem, 100.0, true),
        line1: w.graph(&mem, 100.0, false),
        stats,
        segs,
        ..Default::default()
    }
}

fn disk_view(d: &disks::Disk, w: &Window, last: &perf::Point) -> View {
    let r = disk(last, &d.dev);
    let (dr, dw) = (w.series(|p| disk(p, &d.dev).read), w.series(|p| disk(p, &d.dev).write));
    let max = perf::nice_max(peak(&dr, &dw), 1e6);
    let busy = w.series(|p| disk(p, &d.dev).busy);
    let mut stats = vec![
        st_item(tr("Active time"), format!("{:.0}%", r.busy)),
        st_item(tr("Response time"), format!("{:.1} ms", r.wait)),
        st_item(tr("Capacity"), size(d.size)),
        st_item(tr("Type"), d.kind.to_string()),
        st_item(tr("Read in total"), size(d.now.read_bytes)),
        st_item(tr("Written in total"), size(d.now.write_bytes)),
    ];
    if let Some(t) = d.temp {
        stats.push(st_item(tr("Temperature"), format!("{t:.0} °C")));
    }
    View {
        title: format!("{} ({})", tr("Disk"), d.dev),
        model: d.model.clone(),
        big: rate(r.read),
        big2: rate(r.write),
        legend: tr("Read speed"),
        legend2: tr("Write speed"),
        top: rate(max),
        area: w.graph(&dr, max, true),
        line1: w.graph(&dr, max, false),
        line2: w.graph(&dw, max, false),
        stats,
        minis: vec![w.mini(tr("Active time"), format!("{:.0}%", r.busy), &busy)],
        mini_cols: 1,
        parts: d.parts.iter().map(volume).collect(),
        ..Default::default()
    }
}

fn net_view(n: &nets::Nic, snap: &perf::Snap, w: &Window, last: &perf::Point) -> View {
    let (rx, tx) = net(last, &n.name);
    let (nr, nt) = (w.series(|p| net(p, &n.name).0), w.series(|p| net(p, &n.name).1));
    let max = perf::nice_max(peak(&nr, &nt), 1e5);
    let link = n.link.as_ref();
    let mut stats = vec![
        st_item(tr("Status"), if n.up { trc("task manager", "Connected") } else { trc("task manager", "Not connected") }),
        st_item(trc("task manager", "IP address"), or_dash(link.map(|l| l.ip.clone()))),
        st_item(trc("task manager", "Gateway"), or_dash(link.map(|l| l.gateway.clone()))),
        st_item("DNS".into(), or_dash(link.map(|l| l.dns.clone()))),
        st_item(trc("task manager", "Link speed"), or_dash(n.speed.map(|s| format!("{s} Mbit/s")))),
        st_item("MAC".into(), or_dash(Some(n.mac.clone()))),
    ];
    if n.wifi
        && let Some(l) = link
    {
        stats.push(st_item(trc("task manager", "Signal"), format!("{}%", l.signal)));
    }
    let total = snap.nets.iter().find(|x| x.0 == n.name);
    stats.push(st_item(tr("Received in total"), size(total.map(|t| t.1).unwrap_or(0))));
    stats.push(st_item(tr("Sent in total"), size(total.map(|t| t.2).unwrap_or(0))));
    stats.push(st_item(tr("Peak receive"), rate(nr.iter().cloned().fold(0.0, f64::max))));
    View {
        title: nic_title(n),
        model: link.map(|l| l.name.clone()).unwrap_or_default(),
        big: rate(rx),
        big2: rate(tx),
        legend: tr("Receive"),
        legend2: tr("Send"),
        top: rate(max),
        area: w.graph(&nr, max, true),
        line1: w.graph(&nr, max, false),
        line2: w.graph(&nt, max, false),
        stats,
        ..Default::default()
    }
}

fn gpu_view(g: &gpu::Gpu, i: usize, w: &Window) -> View {
    let card = |k: usize| w.series(|p| p.gpus.get(i).map(|g| g[k]).unwrap_or(0.0));
    let load = card(0);
    let pct = |v: Option<u32>| or_dash(v.map(|v| format!("{v}%")));
    let mhz = |v: Option<u32>| or_dash(v.map(|v| format!("{v} MHz")));
    let mut stats = vec![
        st_item(tr("Video memory"), format!("{} / {}", size(g.mem_used), size(g.mem_total))),
        st_item(tr("Temperature"), or_dash(g.temp.map(|t| format!("{t} °C")))),
        st_item(tr("Fan"), pct(g.fan)),
        st_item(tr("Core clock"), mhz(g.core_mhz)),
        st_item(tr("Memory clock"), mhz(g.mem_mhz)),
        st_item(tr("Driver version"), g.driver.clone()),
    ];
    if let Some((gen_now, lanes, gen_max)) = g.pcie {
        stats.push(st_item("PCIe".into(), format!("Gen {gen_now}/{gen_max} ×{lanes}")));
    }
    match (g.watts, g.watts_limit) {
        (Some(w), Some(l)) => stats.push(st_item(trc("task manager", "Power"), format!("{w:.0} / {l:.0} W"))),
        (Some(w), None) => stats.push(st_item(trc("task manager", "Power"), format!("{w:.0} W"))),
        _ => {}
    }
    View {
        title: "GPU".into(),
        model: g.name.clone(),
        big: pct(g.usage),
        big2: size(g.mem_used),
        legend: tr("Utilization"),
        legend2: tr("Video memory"),
        top: "100%".into(),
        area: w.graph(&load, 100.0, true),
        line1: w.graph(&load, 100.0, false),
        line2: w.graph(&card(1), 100.0, false),
        stats,
        minis: vec![w.mini(tr("Video encode"), pct(g.encoder), &card(2)), w.mini(tr("Video decode"), pct(g.decoder), &card(3))],
        mini_cols: 2,
        ..Default::default()
    }
}

pub fn render_perf(ui: &MainWindow, st: &mut State) {
    let Some(f) = &st.frame else { return };
    let interval = st.ctl.interval_ms.load(std::sync::atomic::Ordering::Relaxed);
    let w = Window::new(&st.hist, (st.window_s * 1000 / interval) as usize);
    let last = w.points.last().map(|p| (*p).clone()).unwrap_or_default();
    let used = f.snap.mem_total.saturating_sub(f.snap.mem_avail);
    let ghz = f.snap.mhz.map(|m| format!("{:.2} GHz", m / 1000.0)).unwrap_or_else(|| "—".into());

    // what was chosen may be gone (a disk pulled out), or be "the first network card"
    let mut sel = st.perf_sel.clone();
    match &sel {
        Sel::Disk(d) if !f.snap.disks.iter().any(|x| x.dev == *d) => sel = Sel::Cpu,
        Sel::Net(n) if !f.nics.iter().any(|x| x.name == *n) => sel = f.nics.first().map(|x| Sel::Net(x.name.clone())).unwrap_or(Sel::Cpu),
        _ => {}
    }

    let mut tiles = vec![];
    let mut meta = vec![];
    let mut tile = |of: Sel, title: String, sub: String, a: SharedString, b: SharedString| {
        tiles.push(Tile { title: ss(title), sub: ss(sub), spark: a, spark2: b, sel: of == sel });
        meta.push(of);
    };
    tile(Sel::Cpu, tr("CPU"), format!("{}   {}", percent(last.cpu), ghz), w.spark(&w.series(|p| p.cpu), 100.0), ss(""));
    tile(Sel::Mem, trc("task manager", "Memory"), format!("{} / {}  ({:.0}%)", size(used), size(f.snap.mem_total), last.mem), w.spark(&w.series(|p| p.mem), 100.0), ss(""));
    for d in &f.snap.disks {
        let busy = w.series(|p| disk(p, &d.dev).busy);
        tile(Sel::Disk(d.dev.clone()), format!("{} ({})", tr("Disk"), d.dev), format!("{}   {:.0}%", d.kind, disk(&last, &d.dev).busy), w.spark(&busy, 100.0), ss(""));
    }
    for n in &f.nics {
        let (nr, nt) = (w.series(|p| net(p, &n.name).0), w.series(|p| net(p, &n.name).1));
        let max = perf::nice_max(peak(&nr, &nt), 1e5);
        let (rx, tx) = net(&last, &n.name);
        let sub = if n.up { format!("↓ {}   ↑ {}", rate(rx), rate(tx)) } else { trc("task manager", "Not connected") };
        tile(Sel::Net(n.name.clone()), nic_title(n), sub, w.spark(&nr, max), w.spark(&nt, max));
    }
    for (i, g) in f.gpus.iter().enumerate() {
        let title = if f.gpus.len() > 1 { format!("GPU {i}") } else { "GPU".into() };
        let temp = g.temp.map(|t| format!("{t} °C")).unwrap_or_default();
        let load = w.series(|p| p.gpus.get(i).map(|g| g[0]).unwrap_or(0.0));
        tile(Sel::Gpu(i), title, format!("{}%   {temp}", g.usage.unwrap_or(0)), w.spark(&load, 100.0), ss(""));
    }

    let view = match &sel {
        Sel::Cpu => cpu_view(st, &w, &last, &ghz),
        Sel::Mem => mem_view(&f.snap, &w, &last),
        Sel::Disk(dev) => f.snap.disks.iter().find(|d| d.dev == *dev).map(|d| disk_view(d, &w, &last)).unwrap_or_default(),
        Sel::Net(name) => f.nics.iter().find(|n| n.name == *name).map(|n| net_view(n, &f.snap, &w, &last)).unwrap_or_default(),
        Sel::Gpu(i) => f.gpus.get(*i).map(|g| gpu_view(g, *i, &w)).unwrap_or_default(),
    };
    st.perf_sel = sel;
    st.tiles.set_vec(tiles);
    st.tmeta = meta;
    st.stats.set_vec(view.stats);
    st.minis.set_vec(view.minis);
    st.parts.set_vec(view.parts);
    st.segs.set_vec(view.segs);
    ui.set_mini_cols(view.mini_cols.max(1) as i32);
    ui.set_p_title(ss(view.title));
    ui.set_p_model(ss(view.model));
    ui.set_p_big(ss(view.big));
    ui.set_p_big2(ss(view.big2));
    ui.set_p_legend1(ss(view.legend));
    ui.set_p_legend2(ss(view.legend2));
    ui.set_p_top(ss(view.top));
    ui.set_p_area(ss(view.area));
    ui.set_p_line1(ss(view.line1));
    ui.set_p_line2(ss(view.line2));
    ui.set_p_left(ss(fill(&tr("{n} s"), &[("n", &st.window_s)])));
    ui.set_p_right(ss("0"));
}
