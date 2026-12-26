//! The first page: what the computer is doing, said in one sentence, and every program as a piece of a map whose
//! size is what the program takes. The last five minutes are kept, so the whole page can be taken back to any moment
//! of them: the sentence, the map and the numbers are then those of that moment.
use crate::{Block, Frame, MainWindow, Mark, Page, State, end, fill, group, percent, render, size, ss, tr, trc};
use slint::{ComponentHandle, Model};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// how far back the page can go
const KEEP: Duration = Duration::from_secs(300);
/// programs kept for each moment and shown on the map; the rest is one piece
const MOST: usize = 14;
/// a program smaller than this share of the map is part of the rest, unless it has a window
const LEAST: f64 = 0.02;
/// load is averaged over this long: a map that jumps every second cannot be read or clicked
const SMOOTH: Duration = Duration::from_secs(8);
/// how long "… closed" with its button stays
const NOTICE: Duration = Duration::from_secs(30);

/// a program is its first process: the pid alone may be given to another one later
pub type Key = (u32, u64);

#[derive(Clone)]
pub struct App {
    key: Key,
    name: String,
    icon: Option<String>,
    cpu: f64,
    mem: u64,
    window: bool,
    frozen: bool,
    count: usize,
}

pub struct Moment {
    at: Instant,
    cpu: f64,
    total: u64,
    avail: u64,
    temp: Option<f64>,
    apps: Vec<App>,
}

/// a program that the user has asked to end, and what is needed to open it again
#[derive(Clone)]
struct Leaving {
    key: Key,
    name: String,
    mem: u64,
    desktop: Option<String>,
}

#[derive(Default)]
pub struct Now {
    moments: VecDeque<Moment>,
    /// the moment the page is taken back to
    back: Option<Instant>,
    pub sel: Option<Key>,
    by_cpu: bool,
    /// which program each piece of the map stands for; a piece keeps its place in the list, so it can glide
    slots: Vec<Option<Key>>,
    /// what the map was laid out from: it is laid out again only when that has changed enough to see
    laid: Vec<(Key, f64)>,
    rects: HashMap<Key, [f64; 4]>,
    aspect: f64,
    leaving: Vec<Leaving>,
    closed: Option<(Leaving, Instant)>,
}

/// everything that has no piece of its own
const REST: Key = (0, 0);

/// Pieces of a `w`×`h` field with the areas of `weights` (biggest first), each as close to a square as it gets.
fn squarify(weights: &[f64], w: f64, h: f64) -> Vec<[f64; 4]> {
    let sum: f64 = weights.iter().sum();
    let mut out = Vec::with_capacity(weights.len());
    if sum <= 0.0 || w <= 0.0 || h <= 0.0 {
        return vec![[0.0; 4]; weights.len()];
    }
    let areas: Vec<f64> = weights.iter().map(|v| v / sum * w * h).collect();
    let (mut x, mut y, mut rw, mut rh, mut i) = (0.0, 0.0, w, h, 0);
    while i < areas.len() {
        let side = rw.min(rh).max(1e-9);
        // the worst proportion in a row of these pieces along the short side
        let worst = |row: &[f64]| {
            let s: f64 = row.iter().sum();
            row.iter().map(|a| (side * side * a / (s * s)).max(s * s / (side * side * a.max(1e-9)))).fold(0.0, f64::max)
        };
        let mut n = 1;
        while i + n < areas.len() && worst(&areas[i..=i + n]) <= worst(&areas[i..i + n]) {
            n += 1;
        }
        let row = &areas[i..i + n];
        let thick = row.iter().sum::<f64>() / side;
        let mut at = 0.0;
        for a in row {
            let long = a / thick.max(1e-9);
            out.push(if rw >= rh { [x, y + at, thick, long] } else { [x + at, y, long, thick] });
            at += long;
        }
        if rw >= rh {
            x += thick;
            rw -= thick;
        } else {
            y += thick;
            rh -= thick;
        }
        i += n;
    }
    out
}

/// has the map changed enough to be drawn anew: other programs, or one that grew or shrank visibly
fn moved(old: &[(Key, f64)], new: &[(Key, f64)]) -> bool {
    old.len() != new.len()
        || new.iter().any(|(k, v)| match old.iter().find(|(o, _)| o == k) {
            Some((_, was)) => (v - was).abs() > 0.02 && (v - was).abs() > was * 0.2,
            None => true,
        })
}

fn moment(f: &Frame, at: Instant) -> Moment {
    let mut apps: Vec<App> = group::build(&f.samples, &f.windows)
        .iter()
        .map(|g| {
            let all = || g.members.iter().map(|&i| &f.samples[i]);
            let first = &f.samples[g.members[0]].p;
            let known = all().find_map(|s| f.programs.get(&s.p.pid));
            App {
                key: (g.root, first.start),
                name: known.map(|k| k.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| first.name.clone()),
                icon: all().find_map(|s| f.icons.get(&s.p.pid)).cloned(),
                cpu: all().map(|s| s.cpu).sum(),
                mem: all().map(|s| s.p.rss).sum(),
                window: g.app,
                frozen: all().all(|s| matches!(s.p.state, 'T' | 't')),
                count: g.members.len(),
            }
        })
        .filter(|a| a.key.0 != group::KERNEL)
        .collect();
    apps.sort_by(|a, b| b.mem.cmp(&a.mem));
    Moment {
        at,
        cpu: f.point.as_ref().map_or(0.0, |p| p.cpu),
        total: f.snap.mem_total,
        avail: f.snap.mem_avail,
        temp: f.snap.cpu_temp,
        apps,
    }
}

/// the sentence of the page and the one under it
fn say(m: &Moment, cpu: f64, by_load: Option<(&str, f64)>) -> (String, String) {
    let facts = fill(
        &tr("Processor {cpu}, {free} of memory free."),
        &[("cpu", &format!("{cpu:.0} %")), ("free", &size(m.avail))],
    );
    let lead = |s: String| format!("{s} {facts}");
    let biggest = m.apps.iter().max_by_key(|a| a.mem);
    if m.total > 0 && (m.avail as f64) < m.total as f64 * 0.08 {
        let who = biggest.map(|a| fill(&tr("Most of it is held by {name}: {size}."), &[("name", &a.name), ("size", &size(a.mem))])).unwrap_or_default();
        return (tr("Memory is almost full"), lead(who));
    }
    if m.temp.is_some_and(|t| t >= 92.0) {
        return (tr("The processor is very hot"), lead(fill(&tr("It is at {t} °C and may slow itself down."), &[("t", &format!("{:.0}", m.temp.unwrap_or(0.0)))])));
    }
    // one program answers for the load when half of it is its own
    let culprit = by_load.filter(|(_, c)| *c >= cpu * 0.5).map(|(n, c)| fill(&tr("Busiest of all is {name}: {cpu}."), &[("name", &n), ("cpu", &format!("{c:.0} %"))]));
    let title = match cpu {
        c if c >= 80.0 => tr("The computer is at its limit"),
        c if c >= 30.0 => tr("The computer is hard at work"),
        _ => tr("All is calm"),
    };
    if cpu >= 30.0 {
        return (title, lead(culprit.unwrap_or_else(|| tr("The load is shared by many programs."))));
    }
    (title, facts)
}

fn ago(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        fill(&tr("{s} s ago"), &[("s", &s)])
    } else {
        fill(&tr("{m} min {s} s ago"), &[("m", &(s / 60)), ("s", &format!("{:02}", s % 60))])
    }
}

/// a line through `(share of the width, 0..=100)`, on the 600×100 field of the window
fn line(points: &[(f64, f64)], close: bool) -> String {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return String::new() };
    let mut s = String::new();
    for (i, (x, v)) in points.iter().enumerate() {
        s += &format!("{} {:.1} {:.1} ", if i == 0 { "M" } else { "L" }, x * 600.0, 99.0 - v.clamp(0.0, 100.0) * 0.98);
    }
    if close {
        s += &format!("L {:.1} 100 L {:.1} 100 Z", last.0 * 600.0, first.0 * 600.0);
    }
    s
}

impl Now {
    pub fn remember(&mut self, f: &Frame) {
        if f.point.is_none() {
            return;
        }
        let at = Instant::now();
        self.moments.push_back(moment(f, at));
        while self.moments.front().is_some_and(|m| at.duration_since(m.at) > KEEP) {
            self.moments.pop_front();
        }
        // the moment looked at has left the memory
        if self.back.zip(self.moments.front()).is_some_and(|(b, first)| b < first.at) {
            self.back = None;
        }
        let here: HashSet<Key> = self.moments.back().map(|m| m.apps.iter().map(|a| a.key).collect()).unwrap_or_default();
        if let Some(i) = self.leaving.iter().position(|l| !here.contains(&l.key)) {
            self.closed = Some((self.leaving.remove(i), at));
        }
        if self.closed.as_ref().is_some_and(|(_, t)| at.duration_since(*t) > NOTICE) {
            self.closed = None;
        }
        if self.back.is_none() && self.sel.is_some_and(|k| !here.contains(&k)) {
            self.sel = None;
        }
    }

    /// what the chosen program is called
    pub fn name(&self) -> Option<String> {
        let key = self.sel?;
        self.moments.iter().rev().find_map(|m| m.apps.iter().find(|a| a.key == key)).map(|a| a.name.clone())
    }

    /// the place in the memory of the moment that is shown
    fn shown(&self) -> Option<usize> {
        let last = self.moments.len().checked_sub(1)?;
        Some(self.back.and_then(|b| self.moments.iter().position(|m| m.at >= b)).unwrap_or(last))
    }

    /// how much time the line shows: it grows with what is remembered
    fn span(&self) -> Duration {
        let have = self.moments.front().zip(self.moments.back()).map_or(0, |(a, b)| b.at.duration_since(a.at).as_secs());
        Duration::from_secs(if have <= 60 { 60 } else if have <= 120 { 120 } else { KEEP.as_secs() })
    }

    /// average load of every program over the last seconds before moment `i`
    fn loads(&self, i: usize) -> (f64, HashMap<Key, f64>) {
        let end = self.moments[i].at;
        let part: Vec<&Moment> = self.moments.iter().take(i + 1).rev().take_while(|m| end.duration_since(m.at) <= SMOOTH).collect();
        let n = part.len() as f64;
        let mut by: HashMap<Key, f64> = HashMap::new();
        for a in part.iter().flat_map(|m| &m.apps) {
            *by.entry(a.key).or_default() += a.cpu / n;
        }
        (part.iter().map(|m| m.cpu).sum::<f64>() / n, by)
    }

    /// go to a moment by its share of the line
    fn go(&mut self, frac: f64) {
        let Some(last) = self.moments.back().map(|m| m.at) else { return };
        let before = self.span().mul_f64(1.0 - frac.clamp(0.0, 1.0));
        let near = |m: &&Moment| {
            let d = last.duration_since(m.at);
            if d > before { d - before } else { before - d }
        };
        let to = self.moments.iter().min_by_key(near).map(|m| m.at);
        self.back = to.filter(|t| *t != last);
    }

    fn step(&mut self, delta: i32) {
        let Some(i) = self.shown() else { return };
        let to = (i as i64 + delta as i64).clamp(0, self.moments.len() as i64 - 1) as usize;
        self.back = (to + 1 < self.moments.len()).then(|| self.moments[to].at);
    }

    /// programs with a window that came and went, by their place on the line
    fn events(&self, last: Instant, span: Duration) -> Vec<(f64, Instant, bool, String)> {
        let mut out = vec![];
        for (a, b) in self.moments.iter().zip(self.moments.iter().skip(1)) {
            let x = 1.0 - last.duration_since(b.at).as_secs_f64() / span.as_secs_f64();
            let mut diff = |from: &Moment, to: &Moment, opened: bool| {
                for p in to.apps.iter().filter(|p| p.window && !from.apps.iter().any(|o| o.key == p.key)) {
                    out.push((x, b.at, opened, p.name.clone()));
                }
            };
            diff(a, b, true);
            diff(b, a, false);
        }
        out
    }
}

/// the processes of the chosen program that are there now
pub fn pids(st: &State) -> Vec<u32> {
    let (Some(f), Some(key)) = (&st.frame, st.now.sel) else { return vec![] };
    group::build(&f.samples, &f.windows)
        .iter()
        .find(|g| g.root == key.0 && f.samples[g.members[0]].p.start == key.1)
        .map(|g| g.members.iter().map(|&i| f.samples[i].p.pid).collect())
        .unwrap_or_default()
}

/// remember what is being ended, so that the page can say it is gone and offer it again
pub fn leaving(st: &mut State) {
    let Some(key) = st.now.sel else { return };
    let desktop = st.frame.as_ref().and_then(|f| pids(st).iter().find_map(|p| f.programs.get(p)).and_then(|p| p.desktop.clone()));
    let Some(a) = st.now.moments.back().and_then(|m| m.apps.iter().find(|a| a.key == key)) else { return };
    let l = Leaving { key, name: a.name.clone(), mem: a.mem, desktop };
    st.now.leaving.retain(|o| o.key != key);
    st.now.leaving.push(l);
}

pub fn render_now(ui: &MainWindow, st: &mut State) {
    let p = ui.global::<Page>();
    let Some(i) = st.now.shown() else { return };
    let (cpu, loads) = st.now.loads(i);
    let now = &mut st.now;
    let last = now.moments[now.moments.len() - 1].at;
    let span = now.span();
    let m = &now.moments[i];
    let load = |a: &App| loads.get(&a.key).copied().unwrap_or(0.0);

    let top = m.apps.iter().max_by(|a, b| load(a).total_cmp(&load(b))).map(|a| (a.name.as_str(), load(a)));
    let (title, lead) = say(m, cpu, top);
    p.set_title(ss(title));
    p.set_lead(ss(lead));

    // ---- the map
    let weight = |a: &App| if now.by_cpu { load(a) } else { a.mem as f64 };
    let sum: f64 = m.apps.iter().map(weight).sum::<f64>().max(1e-9);
    let (w, h) = (p.get_map_width() as f64, p.get_map_height() as f64);
    // in a small window a small share has no room for a name: it goes to the rest, a program with a window keeps its icon
    let least = |px: f64| LEAST.max(px * px / (w * h).max(1.0)).min(0.05);
    let (icon, name) = (least(58.0), least(76.0));
    let mut parts: Vec<(Key, f64)> = m.apps.iter().filter(|a| a.window || weight(a) / sum >= name).map(|a| (a.key, (weight(a) / sum).max(icon))).collect();
    // programs with a window go first when there is no room for all
    let window: HashSet<Key> = m.apps.iter().filter(|a| a.window).map(|a| a.key).collect();
    parts.sort_by(|a, b| (window.contains(&b.0), b.1).partial_cmp(&(window.contains(&a.0), a.1)).unwrap_or(std::cmp::Ordering::Equal));
    parts.truncate(MOST);
    parts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let own: HashSet<Key> = parts.iter().map(|p| p.0).collect();
    let rest: Vec<&App> = m.apps.iter().filter(|a| !own.contains(&a.key)).collect();
    // it is the last piece whatever its size: it is not a program
    parts.push((REST, (rest.iter().map(|a| weight(a)).sum::<f64>() / sum).max(icon)));
    let aspect = if h > 0.0 { w / h } else { 0.0 };
    if moved(&now.laid, &parts) || (aspect - now.aspect).abs() > now.aspect * 0.1 {
        let rects = squarify(&parts.iter().map(|p| p.1).collect::<Vec<_>>(), aspect.max(0.1), 1.0);
        now.rects = parts.iter().zip(rects).map(|(p, r)| (p.0, [r[0] / aspect.max(0.1), r[1], r[2] / aspect.max(0.1), r[3]])).collect();
        now.laid = parts.clone();
        now.aspect = aspect;
    }
    let latest: HashSet<Key> = now.moments[now.moments.len() - 1].apps.iter().map(|a| a.key).collect();
    for s in now.slots.iter_mut() {
        if s.is_some_and(|k| !now.rects.contains_key(&k)) {
            *s = None;
        }
    }
    let mut fresh = HashSet::new();
    for (k, _) in &now.laid {
        if !now.slots.contains(&Some(*k)) {
            fresh.insert(*k);
            match now.slots.iter_mut().find(|s| s.is_none()) {
                Some(s) => *s = Some(*k),
                None => now.slots.push(Some(*k)),
            }
        }
    }
    // each piece carries the load of its program up to the moment that is shown
    let mut pulse: HashMap<Key, Vec<(f64, f64)>> = HashMap::new();
    let from = m.at.checked_sub(Duration::from_secs(60));
    for o in now.moments.iter().take(i + 1).filter(|o| from.is_none_or(|f| o.at >= f)) {
        let x = 1.0 - m.at.duration_since(o.at).as_secs_f64() / 60.0;
        for a in o.apps.iter().filter(|a| own.contains(&a.key)) {
            pulse.entry(a.key).or_default().push((x, a.cpu));
        }
    }
    for (n, slot) in now.slots.iter().enumerate() {
        let old = st.blocks.row_data(n);
        let Some(key) = slot else {
            // it fades where it was
            if let Some(mut b) = old.filter(|b| b.live) {
                b.live = false;
                b.sel = false;
                st.blocks.set_row_data(n, b);
            }
            continue;
        };
        let r = now.rects[key];
        let mut b = Block { x: r[0] as f32, y: r[1] as f32, w: r[2] as f32, h: r[3] as f32, live: true, fresh: fresh.contains(key), ..Default::default() };
        if *key == REST {
            b.rest = true;
            b.name = ss(tr("Everything else"));
            b.value = ss(if now.by_cpu { percent(rest.iter().map(|a| load(a)).sum()) } else { size(rest.iter().map(|a| a.mem).sum()) });
            b.note = ss(fill(&tr("{n} small programs and services"), &[("n", &rest.len())]));
        } else if let Some(a) = m.apps.iter().find(|a| a.key == *key) {
            b.name = ss(&a.name);
            (b.value, b.note) = match now.by_cpu {
                true => (ss(percent(load(a))), ss(size(a.mem))),
                false => (ss(size(a.mem)), ss(percent(load(a)))),
            };
            b.sel = now.sel == Some(*key);
            b.heat = (load(a) / 25.0).clamp(0.0, 1.0) as f32;
            b.tag = ss(if !latest.contains(key) { tr("Closed since") } else if a.frozen { tr("Frozen") } else { String::new() });
            b.still = a.frozen || !latest.contains(key);
            // the busiest second of the last minute reaches the top, but never less than 5 % of the processor
            if let Some(v) = pulse.get(key) {
                let max = v.iter().map(|v| v.1).fold(5.0, f64::max);
                b.pulse = ss(line(&v.iter().map(|(x, v)| (*x, v / max * 100.0)).collect::<Vec<_>>(), false));
            }
            if let Some(path) = &a.icon {
                let img = st.images.entry(path.clone()).or_insert_with(|| slint::Image::load_from_path(std::path::Path::new(path)).ok());
                if let Some(img) = img {
                    b.icon = img.clone();
                    b.has_icon = true;
                }
            }
        }
        match n < st.blocks.row_count() {
            true => st.blocks.set_row_data(n, b),
            false => st.blocks.push(b),
        }
    }
    let used = if m.total > 0 { 1.0 - m.avail as f64 / m.total as f64 } else { 0.0 };
    p.set_used(used as f32);
    p.set_by_cpu(now.by_cpu);
    p.set_free(ss(if now.by_cpu { String::new() } else { size(m.avail) }));

    // ---- the line of time
    let x = |at: Instant| 1.0 - last.duration_since(at).as_secs_f64() / span.as_secs_f64();
    let seen: Vec<&Moment> = now.moments.iter().filter(|m| last.duration_since(m.at) <= span).collect();
    let load_line: Vec<(f64, f64)> = seen.iter().map(|m| (x(m.at), m.cpu)).collect();
    let mem_line: Vec<(f64, f64)> = seen.iter().map(|m| (x(m.at), if m.total > 0 { 100.0 - m.avail as f64 / m.total as f64 * 100.0 } else { 0.0 })).collect();
    p.set_t_area(ss(line(&load_line, true)));
    p.set_t_cpu(ss(line(&load_line, false)));
    p.set_t_mem(ss(line(&mem_line, false)));
    p.set_t_from(ss(fill(&trc("task manager", "{n} min"), &[("n", &(span.as_secs() / 60))])));
    p.set_t_at(x(m.at) as f32);
    p.set_t_back(now.back.is_some());
    let events = now.events(last, span);
    // what happened within a few seconds of the moment is told beside its time
    let near = events.iter().filter(|e| now.back.is_some() && if e.1 > m.at { e.1 - m.at } else { m.at - e.1 } <= Duration::from_secs(3)).next_back();
    let what = near.map(|(_, _, opened, name)| fill(&if *opened { tr("{name} opened") } else { tr("{name} closed") }, &[("name", name)]));
    let when = if now.back.is_some() { ago(last.duration_since(m.at)) } else { trc("task manager", "Now") };
    p.set_t_words(ss(match what {
        Some(w) => format!("{when}  ·  {w}"),
        None => when,
    }));
    st.marks.set_vec(events.iter().filter(|e| e.0 >= 0.0).map(|e| Mark { at: e.0 as f32, opened: e.2 }).collect::<Vec<_>>());

    // ---- what can be done
    let chosen = now.sel.and_then(|k| m.apps.iter().find(|a| a.key == k).map(|a| (a.clone(), latest.contains(&k))));
    let frozen = now.sel.and_then(|k| now.moments.back()?.apps.iter().find(|a| a.key == k)).is_some_and(|a| a.frozen);
    p.set_frozen(frozen);
    let closed = now.closed.as_ref().map(|(l, _)| l.clone());
    p.set_gone(ss(closed.as_ref().map(|l| fill(&tr("{name} closed. It held {size} of memory."), &[("name", &l.name), ("size", &size(l.mem))])).unwrap_or_default()));
    p.set_again(closed.is_some_and(|l| l.desktop.is_some()));
    let text = match &chosen {
        Some((a, true)) => fill(&tr("{name}  ·  {size}  ·  processor {cpu}  ·  processes: {n}"), &[("name", &a.name), ("size", &size(a.mem)), ("cpu", &percent(a.cpu)), ("n", &a.count)]),
        Some((a, false)) => fill(&tr("{name} is not running any more"), &[("name", &a.name)]),
        None => String::new(),
    };
    p.set_picked(ss(text));
    let live = chosen.as_ref().is_some_and(|c| c.1);
    p.set_can_end(live);
    p.set_can_window(live && chosen.as_ref().is_some_and(|c| c.0.window));
    // only a program with a window is frozen here: the panel or a service would take the desktop with it
    p.set_can_freeze(live && chosen.is_some_and(|c| c.0.window && !end::vital(&c.0.name)));
}

/// up and down go through the pieces from the biggest to the smallest
pub fn walk(ui: &MainWindow, st: &mut State, delta: i32) {
    let keys: Vec<Key> = st.now.laid.iter().map(|p| p.0).filter(|k| *k != REST).collect();
    let Some(last) = keys.len().checked_sub(1) else { return };
    let at = st.now.sel.and_then(|s| keys.iter().position(|k| *k == s));
    let to = match at {
        Some(a) => (a as i64 + delta as i64).clamp(0, last as i64) as usize,
        None if delta > 0 => 0,
        None => last,
    };
    st.now.sel = Some(keys[to]);
    st.msg.clear();
    render(ui, st);
}

/// a right click or a menu key on piece `i`; false when there is no program there
pub fn pick(st: &mut State, i: usize) -> bool {
    match st.now.slots.get(i).copied().flatten().filter(|k| *k != REST) {
        Some(k) => {
            st.now.sel = Some(k);
            true
        }
        None => false,
    }
}

fn again(ui: &MainWindow, st: &mut State) {
    let Some((l, _)) = st.now.closed.take() else { return };
    let Some(id) = l.desktop else { return };
    let id = id.trim_end_matches(".desktop").to_string();
    // in a scope of its own, or it would count as a part of this window
    let run = std::process::Command::new("systemd-run")
        .args(["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "--", "gtk-launch", &id])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn();
    let failed = fill(&tr("Could not open {name}. Open it from the menu."), &[("name", &l.name)]);
    st.msg = match run {
        Ok(mut c) => {
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                if c.wait().is_ok_and(|s| s.success()) {
                    return;
                }
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    crate::with_state(|st| {
                        st.msg = failed;
                        render(&ui, st);
                    });
                });
            });
            String::new()
        }
        Err(_) => failed,
    };
    render(ui, st);
}

fn window(st: &State) {
    let Some(f) = &st.frame else { return };
    let Some(id) = pids(st).iter().find_map(|p| f.programs.get(p)).map(|p| p.window.clone()) else { return };
    std::thread::spawn(move || {
        let _ = kvarts_ipc::blocking::call("wm", &kvarts_proto::Command::Activate { id }, Duration::from_millis(500), |_: kvarts_proto::Event| Some(()));
    });
}

pub fn connect(ui: &MainWindow) {
    use crate::{on, on0};
    let p = ui.global::<Page>();
    p.on_block_click(on(ui, |ui, st, i: i32| {
        let was = st.now.sel;
        if !pick(st, i as usize) || st.now.sel == was {
            st.now.sel = None;
        }
        st.msg.clear();
        render(ui, st);
    }));
    p.on_map_by(on(ui, |ui, st, cpu: bool| {
        st.now.by_cpu = cpu;
        render(ui, st);
    }));
    p.on_time_go(on(ui, |ui, st, x: f32| {
        st.now.go(x as f64);
        render(ui, st);
    }));
    p.on_time_step(on(ui, |ui, st, d: i32| {
        st.now.step(d);
        render(ui, st);
    }));
    p.on_time_now(on0(ui, |ui, st| {
        // the first Escape comes back to now, the next one lets go of the program
        if st.now.back.take().is_none() {
            st.now.sel = None;
        }
        render(ui, st);
    }));
    p.on_open_again(on0(ui, again));
    p.on_show_window(on0(ui, |_, st| window(st)));
    p.on_freeze(on(ui, |ui, st, stop: bool| crate::act::pause_or_go(ui, st, stop)));
}

/// a program that has a window, from what the window manager and the .desktop files say
#[derive(Clone, Default)]
pub struct Known {
    pub name: String,
    pub desktop: Option<String>,
    pub window: String,
}

/// .desktop files by id and by window class
pub struct Programs(HashMap<String, (String, String)>);

impl Programs {
    pub fn load() -> Programs {
        let mut map = HashMap::new();
        let set = kvarts_config::Store::load().get("locale.lang");
        let lang = kvarts_config::i18n::ui_lang(set.as_ref().and_then(|v| v.as_str()));
        let mut apps = kvarts_config::desktop::applications(&lang);
        apps.sort_by_key(|a| a.hidden || a.no_display);
        for a in apps {
            for k in [a.id.trim_end_matches(".desktop").to_lowercase(), a.wm_class.to_lowercase()] {
                if !k.is_empty() {
                    map.entry(k).or_insert_with(|| (a.id.clone(), a.name.clone()));
                }
            }
        }
        Programs(map)
    }

    pub fn known(&self, app: &str, window: &str) -> Known {
        let found = self.0.get(&app.trim_end_matches(".desktop").to_lowercase());
        Known { name: found.map(|f| f.1.clone()).unwrap_or_default(), desktop: found.map(|f| f.0.clone()), window: window.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(pid: u32, name: &str, cpu: f64, mem: u64) -> App {
        App { key: (pid, 1), name: name.into(), icon: None, cpu, mem, window: true, frozen: false, count: 1 }
    }

    fn at(t: Instant, s: u64, cpu: f64, apps: Vec<App>) -> Moment {
        Moment { at: t + Duration::from_secs(s), cpu, total: 1000, avail: 600, temp: None, apps }
    }

    #[test]
    fn the_map_is_filled_without_gaps_and_areas_are_the_weights() {
        let v = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
        let r = squarify(&v, 6.0, 4.0);
        for (r, v) in r.iter().zip(v) {
            assert!((r[2] * r[3] - v).abs() < 1e-6);
            assert!(r[0] >= -1e-9 && r[1] >= -1e-9 && r[0] + r[2] <= 6.0 + 1e-6 && r[1] + r[3] <= 4.0 + 1e-6);
            assert!((r[2] / r[3]).max(r[3] / r[2]) < 4.0, "{r:?}");
        }
        assert_eq!(squarify(&[0.0, 0.0], 6.0, 4.0).len(), 2);
    }

    #[test]
    fn small_changes_leave_the_map_alone() {
        let a = [((1, 1), 0.5), ((2, 1), 0.5)];
        assert!(!moved(&a, &[((1, 1), 0.55), ((2, 1), 0.45)]));
        assert!(moved(&a, &[((1, 1), 0.7), ((2, 1), 0.3)]));
        assert!(moved(&a, &[((1, 1), 0.5), ((3, 1), 0.5)]));
        assert!(moved(&a, &a[..1]));
    }

    #[test]
    fn the_page_goes_back_and_returns() {
        let t = Instant::now();
        let mut n = Now::default();
        for s in 0..=60 {
            n.moments.push_back(at(t, s, s as f64, vec![]));
        }
        assert_eq!((n.span().as_secs(), n.shown()), (60, Some(60)));
        n.go(0.5);
        assert_eq!(n.shown(), Some(30));
        n.step(-5);
        assert_eq!(n.shown(), Some(25));
        n.step(1000);
        assert!(n.back.is_none());
        n.go(1.0);
        assert!(n.back.is_none(), "the right end is now, and now goes on");
    }

    #[test]
    fn a_program_that_came_and_went_is_on_the_line() {
        let t = Instant::now();
        let mut n = Now::default();
        n.moments.push_back(at(t, 0, 0.0, vec![app(1, "a", 0.0, 1)]));
        n.moments.push_back(at(t, 30, 0.0, vec![app(1, "a", 0.0, 1), app(2, "b", 0.0, 1)]));
        n.moments.push_back(at(t, 60, 0.0, vec![app(2, "b", 0.0, 1)]));
        let e: Vec<(f64, bool, String)> = n.events(t + Duration::from_secs(60), n.span()).into_iter().map(|e| (e.0, e.2, e.3)).collect();
        assert_eq!(e, [(0.5, true, "b".to_string()), (1.0, false, "a".to_string())]);
    }

    #[test]
    fn the_sentence_names_who_is_to_blame() {
        let m = at(Instant::now(), 0, 90.0, vec![app(1, "Blender", 80.0, 300)]);
        assert!(say(&m, 90.0, Some(("Blender", 80.0))).1.contains("Blender"));
        assert!(!say(&m, 90.0, Some(("Blender", 10.0))).1.contains("Blender"));
        assert!(!say(&m, 5.0, Some(("Blender", 5.0))).1.contains("Blender"));
        let full = Moment { avail: 20, ..m };
        assert!(say(&full, 5.0, None).1.contains("Blender"));
        assert_ne!(say(&full, 5.0, None).0, tr("All is calm"));
    }
}
