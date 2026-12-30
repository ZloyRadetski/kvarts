//! The window (ui/app.slint). It keeps the curve (`Doc`), draws it, and sends every change to the file and to the
//! sound at once. What other programs change (the volume popup, `kvarts-equalizer off`) is read from the file.

use crate::{
    autoeq, dsp,
    engine::{self, Feed},
    model::{Doc, PRESETS, PRO_DB, SIMPLE_DB, SLOTS},
};
use kvarts_config::{i18n::tr, i18n::trc, store::Store, theme::Themes};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};
use std::{
    cell::{Cell, RefCell},
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    rc::Rc,
    time::{Duration, Instant, SystemTime},
};

slint::include_modules!();

const UNDO: usize = 40;
/// the whole range of the professional graph
const F_LOW: f64 = 20.0;
const F_HIGH: f64 = 20000.0;

fn x_of(freq: f64) -> f64 {
    (freq / F_LOW).ln() / (F_HIGH / F_LOW).ln()
}
fn freq_at(x: f64) -> f64 {
    F_LOW * (F_HIGH / F_LOW).powf(x)
}
fn y_of(db: f64, range: f64) -> f64 {
    0.5 - db / (2.0 * range)
}
fn db_at(y: f64, range: f64) -> f64 {
    (0.5 - y) * 2.0 * range
}
fn snap(v: f64, step: f64) -> f64 {
    let v = (v / step).round() * step;
    if v == 0.0 { 0.0 } else { v }
}

/// how numbers are written in the user's language
#[derive(Clone, Copy)]
struct Words {
    comma: bool,
}

impl Words {
    fn num(self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}").replace('-', "−");
        if self.comma { s.replace('.', ",") } else { s }
    }
    fn hz(self, f: f64) -> String {
        if f < 999.5 {
            return format!("{} {}", self.num(f, 0), tr("Hz"));
        }
        let k = (f / 100.0).round() / 10.0;
        format!("{} {}", self.num(k, if k.fract() == 0.0 { 0 } else { 1 }), tr("kHz"))
    }
    fn db(self, g: f64) -> String {
        format!("{}{} {}", if g > 0.04 { "+" } else { "" }, self.num(if g.abs() < 0.04 { 0.0 } else { g }, 1), tr("dB"))
    }
    /// what was typed: "2,4", "2.4 kHz", "−3"
    fn read(self, text: &str) -> Option<f64> {
        let t = text.trim().to_lowercase().replace(',', ".").replace('−', "-");
        let thousands = t.contains('k') || t.contains('к');
        let digits: String = t.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')).collect();
        digits.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| if thousands { v * 1000.0 } else { v })
    }
}

fn kind_name(k: dsp::Kind) -> String {
    use dsp::Kind::*;
    match k {
        LowShelf => trc("equalizer", "Low shelf"),
        Peak => trc("equalizer", "Bell"),
        HighShelf => trc("equalizer", "High shelf"),
        HighPass => trc("equalizer", "Low cut"),
        LowPass => trc("equalizer", "High cut"),
        Notch => trc("equalizer", "Notch"),
    }
}

/// (from, to, name) of the parts of the range
fn regions() -> [(f64, f64, String); 6] {
    [
        (20.0, 60.0, trc("equalizer", "Sub-bass")),
        (60.0, 200.0, trc("equalizer", "Bass")),
        (200.0, 500.0, trc("equalizer", "Low mids")),
        (500.0, 2000.0, trc("equalizer", "Mids")),
        (2000.0, 6000.0, trc("equalizer", "Presence")),
        (6000.0, 20000.0, trc("equalizer", "Air")),
    ]
}
fn region(f: f64) -> String {
    regions().into_iter().find(|r| f < r.1).map_or_else(|| regions()[5].2.clone(), |r| r.2)
}

// ---- paths, in the square of 1000 the editor stretches over its plot ------------------------------------------

fn line(points: &[(f64, f64)]) -> String {
    points.iter().enumerate().map(|(i, (x, y))| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, x * 1000.0, y.clamp(-0.02, 1.02) * 1000.0)).collect::<Vec<_>>().join(" ")
}
/// the same, closed against the floor
fn area(points: &[(f64, f64)]) -> String {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => format!("{} L{:.1} 1000 L{:.1} 1000 Z", line(points), b.0 * 1000.0, a.0 * 1000.0),
        _ => String::new(),
    }
}
/// every other piece of a line
fn dashed(points: &[(f64, f64)]) -> String {
    points.chunks(3).map(|c| line(&c[..c.len().min(2)])).collect::<Vec<_>>().join(" ")
}
fn sampled(bands: &[crate::model::Band], range: f64) -> Vec<(f64, f64)> {
    let k: Vec<dsp::Coeffs> = bands.iter().map(|b| b.coeffs()).collect();
    // the bands' own frequencies too, so a narrow notch is not stepped over
    let mut at: Vec<f64> = (0..=240).map(|i| i as f64 / 240.0).chain(bands.iter().map(|b| x_of(b.freq))).filter(|x| (0.0..=1.0).contains(x)).collect();
    at.sort_by(f64::total_cmp);
    at.into_iter().map(|x| (x, y_of(k.iter().map(|k| dsp::response_db(k, freq_at(x))).sum(), range))).collect()
}

fn mark(at: f64, text: impl Into<SharedString>) -> CurveMark {
    CurveMark { at: at as f32, text: text.into() }
}
fn choice(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Choice {
    Choice { value: value.into(), label: label.into(), desc: Default::default(), sw: Default::default() }
}
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
/// change the rows in place while their number stays: a part being dragged lives on
fn update<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    if m.row_count() != rows.len() {
        m.set_vec(rows);
        return;
    }
    for (i, r) in rows.into_iter().enumerate() {
        if m.row_data(i).as_ref() != Some(&r) {
            m.set_row_data(i, r);
        }
    }
}

struct App {
    ui: Weak<MainWindow>,
    words: Words,
    doc: RefCell<Doc>,
    undo: RefCell<Vec<Doc>>,
    /// the change in progress: more of the same is one step to undo
    last: RefCell<(String, Option<Instant>)>,
    selected: Cell<usize>,
    solo: Cell<bool>,
    notice: RefCell<String>,
    broken: Cell<bool>,
    feed: Feed,
    points: Rc<VecModel<CurvePoint>>,
    chips: Rc<VecModel<Choice>>,
    stamp: Cell<Option<SystemTime>>,
    /// the recorder behind the curve: what it listens to, and the program
    ears: RefCell<Option<(bool, Child)>>,
    heard_at: Cell<Instant>,
}

fn stamp() -> Option<SystemTime> {
    std::fs::metadata(Doc::path()).and_then(|m| m.modified()).ok()
}

/// a child that does not outlive the window, whichever way the window ends
fn spawn_child(program: &str, args: &[&str]) -> Option<Child> {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // SAFETY: prctl between fork and exec touches nothing of the parent's
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    cmd.spawn().ok()
}

fn each_line(child: &mut Child, ui: Weak<MainWindow>, tell: impl Fn(&Eq<'_>, SharedString) + Send + Clone + 'static) {
    let Some(out) = child.stdout.take() else { return };
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let tell = tell.clone();
            if ui.upgrade_in_event_loop(move |ui| tell(&ui.global::<Eq>(), line.into())).is_err() {
                break;
            }
        }
    });
}

/// the output devices and the chosen one, read away from the window's thread
fn read_outputs(ui: Weak<MainWindow>) {
    std::thread::spawn(move || {
        let list = kvarts_config::source::list("speakers");
        let default = Command::new("pw-metadata").args(["0", "default.audio.sink"]).output().ok()
            .and_then(|o| {
                let t = String::from_utf8_lossy(&o.stdout).into_owned();
                let v = t.split("value:'").nth(1)?.split("' type:").next()?.to_string();
                serde_json::from_str::<serde_json::Value>(&v).ok()?.get("name")?.as_str().map(str::to_string)
            })
            .unwrap_or_default();
        let msg = serde_json::json!({ "default": default, "list": list }).to_string();
        let _ = ui.upgrade_in_event_loop(move |ui| ui.global::<Eq>().invoke_outputs_changed(msg.into()));
    });
}

impl App {
    /// one step of the user's: kept for Undo, saved and heard at once
    fn change(&self, what: &str, f: impl FnOnce(&mut Doc)) {
        let before = self.doc.borrow().clone();
        f(&mut self.doc.borrow_mut());
        if *self.doc.borrow() == before {
            return self.refresh();
        }
        {
            let mut last = self.last.borrow_mut();
            // a drag goes on for as long as the point is held; keys and the wheel while they come in a row
            let same = last.0 == what && (what.starts_with("drag") || last.1.is_some_and(|t| t.elapsed() < Duration::from_millis(800)));
            if !same {
                let mut undo = self.undo.borrow_mut();
                undo.push(before);
                if undo.len() > UNDO {
                    undo.remove(0);
                }
            }
            *last = (what.into(), Some(Instant::now()));
        }
        self.notice.borrow_mut().clear();
        self.apply();
    }

    fn apply(&self) {
        let doc = self.doc.borrow();
        if let Err(e) = doc.save() {
            *self.notice.borrow_mut() = format!("{} {e}", tr("The settings could not be saved:"));
        }
        self.stamp.set(stamp());
        self.feed.send(&doc, self.solo.get().then_some(self.selected.get()));
        drop(doc);
        self.refresh();
    }

    fn undo(&self) {
        let Some(mut old) = self.undo.borrow_mut().pop() else { return };
        {
            let now = self.doc.borrow();
            // power and the mode are not part of the curve
            (old.on, old.pro) = (now.on, now.pro);
        }
        *self.doc.borrow_mut() = old;
        self.last.borrow_mut().0.clear();
        self.solo.set(false);
        self.notice.borrow_mut().clear();
        self.apply();
    }

    fn select(&self, i: usize) {
        let n = self.doc.borrow().bands.len();
        self.selected.set(i.min(n.saturating_sub(1)));
        if self.solo.get() {
            self.feed.send(&self.doc.borrow(), Some(self.selected.get()));
        }
        self.refresh();
    }

    fn refresh(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let q = ui.global::<Eq>();
        let doc = self.doc.borrow();
        let w = self.words;
        let pro = doc.pro;
        if self.selected.get() >= doc.bands.len() {
            self.selected.set(doc.bands.len().saturating_sub(1));
        }
        let sel = self.selected.get();
        q.set_on(doc.on);
        q.set_pro(pro);
        q.set_side(if doc.side_b { "b" } else { "a" }.into());
        q.set_can_undo(!self.undo.borrow().is_empty());
        let preset = doc.preset();
        q.set_preset(PRESETS[preset].0.into());
        q.set_preset_name(tr(PRESETS[preset].1).into());
        q.set_notice(if self.broken.get() && doc.on {
            tr("The sound filter does not start. Details: journalctl --user -u kvarts-equalizer").into()
        } else {
            self.notice.borrow().as_str().into()
        });

        let range = if pro { PRO_DB } else { SIMPLE_DB };
        let rows = [12.0, 6.0, 0.0, -6.0, -12.0].map(|g: f64| mark(y_of(g, range), format!("{}{}", if g > 0.0 { "+" } else { "" }, w.num(g, 0))));
        q.set_rows(model(rows.to_vec()));
        let zero: Vec<(f64, f64)> = (0..=180).map(|i| (i as f64 / 180.0, 0.5)).collect();

        if pro {
            q.set_columns(model([20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0].map(|f: f64| mark(x_of(f), if f < 1000.0 { w.num(f, 0) } else { format!("{}{}", w.num(f / 1000.0, 0), trc("equalizer", "k")) })).to_vec()));
            q.set_regions(model(regions().map(|(a, b, name)| mark((x_of(a) + x_of(b)) / 2.0, name)).to_vec()));
            update(&self.points, doc.bands.iter().enumerate().map(|(i, b)| CurvePoint {
                x: x_of(b.freq) as f32,
                y: y_of(b.gain, range) as f32,
                label: (i + 1).to_string().into(),
                name: format!("{} {}, {}", tr("Point"), i + 1, region(b.freq)).into(),
                value: if b.kind.has_gain() { format!("{} · {}", w.hz(b.freq), w.db(b.gain)) } else { w.hz(b.freq) }.into(),
            }).collect());
            let curve = sampled(&doc.bands, range);
            q.set_curve(line(&curve).into());
            q.set_area(area(&curve).into());
            let mut guides = dashed(&zero);
            if let Some(b) = doc.bands.get(sel) {
                guides = format!("{guides} {}", dashed(&sampled(std::slice::from_ref(b), range)));
            }
            q.set_guides(guides.into());
            q.set_selected(if doc.bands.is_empty() { -1 } else { sel as i32 });
        } else {
            let at = |i: usize| (i as f64 + 0.5) / SLOTS.len() as f64;
            q.set_columns(model((0..SLOTS.len()).map(|i| mark(at(i), w.hz(SLOTS[i].1))).collect()));
            let line_points: Vec<(f64, f64)> = (0..SLOTS.len()).map(|i| (at(i), y_of(doc.place_gain(i).clamp(-range, range), range))).collect();
            update(&self.points, line_points.iter().enumerate().map(|(i, &(x, y))| CurvePoint {
                x: x as f32,
                y: y as f32,
                label: Default::default(),
                name: w.hz(SLOTS[i].1).into(),
                value: w.db(doc.place_gain(i)).into(),
            }).collect());
            q.set_curve(line(&line_points).into());
            q.set_area(area(&line_points).into());
            q.set_guides(dashed(&zero).into());
            q.set_backdrop(Default::default());
            q.set_selected(sel.min(SLOTS.len() - 1) as i32);
            let extra = doc.extra();
            q.set_more(if extra == 0 { SharedString::new() } else { kvarts_config::i18n::trn("{n} more point from the Pro mode", "{n} more points from the Pro mode", extra as u64).replace("{n}", &extra.to_string()).into() });
        }

        q.set_tiles(model((0..PRESETS.len()).map(|i| {
            let bands = doc.preset_bands(i);
            let small: Vec<(f64, f64)> = sampled(&bands, SIMPLE_DB).into_iter().step_by(6).collect();
            PresetTile { id: PRESETS[i].0.into(), name: tr(PRESETS[i].1).into(), curve: line(&small).into(), selected: i == preset }
        }).collect()));

        let short = doc.bands.len() <= 6;
        update(&self.chips, doc.bands.iter().enumerate().map(|(i, b)| choice(i.to_string(), format!("{} · {}", i + 1, if short { region(b.freq) } else { w.hz(b.freq) }))).collect());
        q.set_chip(sel.to_string().into());
        q.set_can_add(doc.bands.len() < dsp::MAX);
        let band = doc.bands.get(sel);
        q.set_has_band(band.is_some());
        q.set_solo(self.solo.get());
        if let Some(b) = band {
            q.set_kind((dsp::Kind::ALL.iter().position(|k| *k == b.kind).unwrap_or(1)).to_string().into());
            q.set_kind_name(kind_name(b.kind).into());
            q.set_has_gain(b.kind.has_gain());
            q.set_freq(w.hz(b.freq).into());
            q.set_gain(w.db(b.gain).into());
            q.set_q(w.num(b.q, 2).into());
        }
        let pre = doc.preamp();
        q.set_headroom(w.db(pre).into());
    }

    /// keys and the wheel over a point: `dx` in steps of frequency, `dy` in steps of gain
    fn nudge(&self, i: usize, dx: i32, dy: i32, fine: bool) {
        let pro = self.doc.borrow().pro;
        self.change(&format!("key{i}:{}{}", dx != 0, dy != 0), |d| {
            if !pro {
                if i < SLOTS.len() {
                    let step = if fine { 0.1 } else { 0.5 };
                    let g = snap(d.place_gain(i) + dy as f64 * step, step).clamp(-SIMPLE_DB, SIMPLE_DB);
                    d.set_place(i, g);
                }
                return;
            }
            let Some(b) = d.bands.get_mut(i) else { return };
            if dx != 0 {
                let step = if fine { 2f64.powf(1.0 / 48.0) } else { 2f64.powf(1.0 / 12.0) };
                b.freq = (b.freq * step.powi(dx)).round().clamp(F_LOW, F_HIGH);
            }
            if dy != 0 && b.kind.has_gain() {
                let step = if fine { 0.1 } else { 0.5 };
                b.gain = (b.gain + dy as f64 * step).clamp(-PRO_DB, PRO_DB);
                b.gain = snap(b.gain, 0.1);
            }
            d.touched();
        });
    }

    fn widen(&self, i: usize, dir: i32, fine: bool) {
        let step: f64 = if fine { 1.04 } else { 1.15 };
        // up on the wheel: wider, which is a lower Q
        self.change(&format!("q{i}"), |d| {
            if let Some(b) = d.bands.get_mut(i) {
                b.q = snap(b.q * step.powi(dir), 0.01).clamp(0.1, 18.0);
                d.touched();
            }
        });
    }

    fn edit_selected(&self, what: &str, f: impl FnOnce(&mut crate::model::Band)) {
        let i = self.selected.get();
        self.change(&format!("{what}{i}"), |d| {
            if let Some(b) = d.bands.get_mut(i) {
                f(b);
                d.touched();
            }
        });
    }

    /// the recorder behind the curve: only the professional window shows what is playing
    fn listen_along(&self) {
        let (pro, on) = {
            let d = self.doc.borrow();
            (d.pro, d.on)
        };
        let mut ears = self.ears.borrow_mut();
        let fine = ears.as_mut().is_some_and(|(filtered, c)| *filtered == on && matches!(c.try_wait(), Ok(None)));
        if fine && pro {
            return;
        }
        if let Some((_, mut c)) = ears.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if !pro {
            return;
        }
        // on: what comes out of the filter; off: there is no filter, and the sound goes out as it is
        let args: &[&str] = if on { &["--of", engine::OUTPUT] } else { &[] };
        if let Some(mut child) = spawn_child("kvarts-spectrum", args) {
            each_line(&mut child, self.ui.clone(), |q, l| q.invoke_heard(l));
            *ears = Some((on, child));
        }
    }

    /// a line of kvarts-spectrum: 64 bands from 40 Hz to 16 kHz and the peak, 0..1000
    fn heard(&self, text: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let q = ui.global::<Eq>();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return };
        let Some(bands) = v["b"].as_array() else { return };
        self.heard_at.set(Instant::now());
        let at: Vec<(f64, f64)> = bands.iter().enumerate().map(|(i, b)| {
            let f = 40.0 * 400f64.powf((i as f64 + 0.5) / bands.len() as f64);
            (x_of(f), 1.0 - b.as_f64().unwrap_or(0.0) / 1000.0 * 0.85)
        }).collect();
        q.set_backdrop(if at.iter().all(|p| p.1 >= 1.0) { SharedString::new() } else { area(&at).into() });
        // the meter shows the top 48 dB
        let peak = v["p"].as_f64().unwrap_or(0.0) / 1000.0;
        let level = ((20.0 * peak.max(1e-6).log10() + 48.0) / 48.0).clamp(0.0, 1.0) as f32;
        q.set_level(level);
        q.set_peak(level.max(q.get_peak() - 0.015));
        q.set_over(peak >= 0.999);
    }

    /// once a second: what was changed from outside, a recorder that ended, a meter left standing
    fn tick(&self) {
        let now = stamp();
        if now != self.stamp.get() {
            self.stamp.set(now);
            let new = Doc::load();
            if new != *self.doc.borrow() {
                *self.doc.borrow_mut() = new;
                self.solo.set(false);
                self.last.borrow_mut().0.clear();
                self.refresh();
            }
        }
        self.listen_along();
        if self.heard_at.get().elapsed() > Duration::from_millis(400)
            && let Some(ui) = self.ui.upgrade()
        {
            let q = ui.global::<Eq>();
            q.set_level(0.0);
            q.set_peak(0.0);
            q.set_over(false);
        }
    }

    fn imported(&self, path: &str) {
        let parsed = std::fs::metadata(path).ok().filter(|m| m.len() < 1 << 20).and_then(|_| std::fs::read_to_string(path).ok()).and_then(|t| autoeq::parse(&t));
        let Some((bands, over)) = parsed else {
            *self.notice.borrow_mut() = tr("This file has no AutoEq filters. Take the “ParametricEQ” text file.");
            return self.refresh();
        };
        let n = bands.len();
        self.change("import", |d| {
            d.bands = bands;
            d.touched();
        });
        self.selected.set(0);
        *self.notice.borrow_mut() = if over == 0 {
            kvarts_config::i18n::trn("{n} filter taken from the file.", "{n} filters taken from the file.", n as u64).replace("{n}", &n.to_string())
        } else {
            tr("Only the first {n} filters of the file fit.").replace("{n}", &n.to_string())
        };
        self.refresh();
    }
}

fn wire(app: &Rc<App>, ui: &MainWindow) {
    let q = ui.global::<Eq>();
    q.set_points(ModelRc::from(app.points.clone()));
    q.set_chips(ModelRc::from(app.chips.clone()));
    q.set_presets(model(PRESETS.iter().map(|p| choice(p.0, tr(p.1))).collect()));
    q.set_kinds(model(dsp::Kind::ALL.iter().enumerate().map(|(i, k)| choice(i.to_string(), kind_name(*k))).collect()));

    macro_rules! on {
        ($name:ident, |$a:ident $(, $arg:ident : $ty:ty)*| $body:expr) => {{
            let $a = app.clone();
            q.$name(move |$($arg: $ty),*| $body);
        }};
    }
    on!(on_set_mode, |a, mode: SharedString| {
        a.doc.borrow_mut().pro = mode == "pro";
        if mode != "pro" && a.solo.replace(false) {
            a.feed.send(&a.doc.borrow(), None);
        }
        a.selected.set(0);
        a.notice.borrow_mut().clear();
        let _ = a.doc.borrow().save();
        a.stamp.set(stamp());
        a.listen_along();
        a.refresh();
    });
    on!(on_set_on, |a, v: bool| {
        a.doc.borrow_mut().on = v;
        a.solo.set(false);
        a.broken.set(false);
        a.apply();
        a.listen_along();
    });
    on!(on_pick_output, |a, name: SharedString| {
        let value = serde_json::json!({ "name": name.as_str() }).to_string();
        let _ = Command::new("pw-metadata").args(["0", "default.configured.audio.sink", &value, "Spa:String:JSON"]).stdout(Stdio::null()).status();
        read_outputs(a.ui.clone());
    });
    on!(on_list_outputs, |a| read_outputs(a.ui.clone()));
    on!(on_outputs_changed, |a, msg: SharedString| {
        let Some(ui) = a.ui.upgrade() else { return };
        let v: serde_json::Value = serde_json::from_str(&msg).unwrap_or_default();
        let list: Vec<(String, String)> = serde_json::from_value(v["list"].clone()).unwrap_or_default();
        let default = v["default"].as_str().unwrap_or_default();
        let q = ui.global::<Eq>();
        q.set_output(default.into());
        q.set_output_name(list.iter().find(|o| o.0 == default).map_or_else(|| tr("Output device"), |o| o.1.clone()).into());
        q.set_outputs(model(list.iter().map(|(n, d)| choice(n.as_str(), d.as_str())).collect()));
    });
    on!(on_pick_preset, |a, id: SharedString| {
        if let Some(i) = PRESETS.iter().position(|p| id == p.0) {
            a.last.borrow_mut().0.clear();
            a.change("preset", |d| d.pick(i));
        }
    });
    on!(on_set_side, |a, side: SharedString| {
        a.last.borrow_mut().0.clear();
        a.change("side", |d| d.side(side == "b"));
    });
    on!(on_undo, |a| a.undo());
    on!(on_picked, |a, i: i32| a.select(i.max(0) as usize));
    on!(on_moved, |a, i: i32, x: f32, y: f32| {
        let (i, x, y) = (i.max(0) as usize, x as f64, y as f64);
        let pro = a.doc.borrow().pro;
        a.change(&format!("drag{i}"), |d| {
            if !pro {
                if i < SLOTS.len() {
                    d.set_place(i, snap(db_at(y, SIMPLE_DB), 0.5).clamp(-SIMPLE_DB, SIMPLE_DB));
                }
                return;
            }
            let Some(b) = d.bands.get_mut(i) else { return };
            let freq = freq_at(x).round().clamp(F_LOW, F_HIGH);
            // the step of the drawing is coarser than a number: an untouched one stays as it is
            if (x_of(b.freq) - x).abs() > 0.0015 {
                b.freq = freq;
            }
            if b.kind.has_gain() {
                b.gain = snap(db_at(y, PRO_DB), 0.1).clamp(-PRO_DB, PRO_DB);
            }
            d.touched();
        });
    });
    on!(on_released, |a| a.last.borrow_mut().0.clear());
    on!(on_nudged, |a, i: i32, dx: i32, dy: i32, fine: bool| a.nudge(i.max(0) as usize, dx, dy, fine));
    on!(on_wheeled, |a, i: i32, dir: i32, fine: bool| a.widen(i.max(0) as usize, -dir, fine));
    on!(on_added, |a, x: f32, y: f32| {
        a.last.borrow_mut().0.clear();
        let mut new = None;
        a.change("add", |d| new = d.add(freq_at(x as f64), db_at(y as f64, PRO_DB)));
        if let Some(i) = new {
            a.select(i);
        }
    });
    on!(on_add_point, |a| {
        a.last.borrow_mut().0.clear();
        let mut new = None;
        a.change("add", |d| new = d.add(600.0, 0.0));
        if let Some(i) = new {
            a.select(i);
        }
    });
    on!(on_cleared, |a, i: i32| {
        let i = i.max(0) as usize;
        a.last.borrow_mut().0.clear();
        a.change("clear", |d| {
            if !d.pro {
                if i < SLOTS.len() {
                    d.set_place(i, 0.0);
                }
            } else if let Some(b) = d.bands.get_mut(i) {
                b.gain = 0.0;
                d.touched();
            }
        });
    });
    on!(on_removed, |a, i: i32| {
        let i = i.max(0) as usize;
        if !a.doc.borrow().pro {
            return;
        }
        a.solo.set(false);
        a.last.borrow_mut().0.clear();
        a.change("remove", |d| {
            if i < d.bands.len() {
                d.bands.remove(i);
                d.touched();
            }
        });
    });
    on!(on_set_kind, |a, v: SharedString| {
        let Some(&k) = v.parse::<usize>().ok().and_then(|i| dsp::Kind::ALL.get(i)) else { return };
        a.edit_selected("kind", |b| {
            b.kind = k;
            if !k.has_gain() {
                b.gain = 0.0;
            }
        });
    });
    on!(on_step_freq, |a, d: i32| a.edit_selected("freq", |b| b.freq = (b.freq * 2f64.powf(d as f64 / 12.0)).round().clamp(F_LOW, F_HIGH)));
    on!(on_step_gain, |a, d: i32| a.edit_selected("gain", |b| b.gain = snap(b.gain + d as f64 * 0.5, 0.1).clamp(-PRO_DB, PRO_DB)));
    on!(on_step_q, |a, d: i32| a.widen(a.selected.get(), d, false));
    on!(on_type_freq, |a, t: SharedString| {
        if let Some(v) = a.words.read(&t) {
            a.edit_selected("typed-freq", |b| b.freq = v.clamp(F_LOW, F_HIGH));
        }
    });
    on!(on_type_gain, |a, t: SharedString| {
        if let Some(v) = a.words.read(&t) {
            a.edit_selected("typed-gain", |b| b.gain = snap(v, 0.1).clamp(-PRO_DB, PRO_DB));
        }
    });
    on!(on_type_q, |a, t: SharedString| {
        if let Some(v) = a.words.read(&t) {
            a.edit_selected("typed-q", |b| b.q = v.clamp(0.1, 18.0));
        }
    });
    on!(on_listen, |a| {
        a.solo.set(!a.solo.get());
        a.feed.send(&a.doc.borrow(), a.solo.get().then_some(a.selected.get()));
        a.refresh();
    });
    on!(on_reset, |a| {
        a.last.borrow_mut().0.clear();
        a.change("reset", |d| d.flatten());
    });
    on!(on_import, |a| {
        let ui = a.ui.clone();
        std::thread::spawn(move || {
            let req = kvarts_dialog::DialogRequest { preset: "file".into(), title: tr("Choose an AutoEq file"), ..Default::default() };
            let path = match kvarts_dialog::pick(req) {
                kvarts_dialog::DialogOutcome::Accepted(p) => p.first().map(|p| p.display().to_string()),
                kvarts_dialog::DialogOutcome::Canceled => return,
                kvarts_dialog::DialogOutcome::Unavailable => None,
            };
            let _ = ui.upgrade_in_event_loop(move |ui| ui.global::<Eq>().invoke_imported(path.unwrap_or_default().into()));
        });
    });
    on!(on_imported, |a, path: SharedString| {
        if path.is_empty() {
            *a.notice.borrow_mut() = tr("The file window could not be opened.");
            a.refresh();
        } else {
            a.imported(&path);
        }
    });
    on!(on_escape, |a| {
        if a.solo.replace(false) {
            a.feed.send(&a.doc.borrow(), None);
            a.refresh();
        } else {
            let _ = slint::quit_event_loop();
        }
    });
    on!(on_heard, |a, l: SharedString| a.heard(&l));
    on!(on_engine_answered, |a, ok: bool| {
        if a.broken.replace(!ok) == ok {
            a.refresh();
        }
    });
}

fn apply_theme(ui: &MainWindow) {
    let store = Store::load();
    let themes = Themes::load();
    let theme = themes.resolve(&store);
    kvarts_ui::apply_look!(ui, theme, themes.style_with(&|k| store.get(k), &theme), |k: &str| store.get(k));
}

fn apply_strings(ui: &MainWindow) {
    let t = ui.global::<Tr>();
    t.set_title(tr("Equalizer").into());
    t.set_simple_name(trc("equalizer", "Simple").into());
    t.set_pro_name(trc("equalizer", "Pro").into());
    t.set_mode(tr("Mode").into());
    t.set_output(tr("Output device").into());
    t.set_preset(tr("Preset").into());
    t.set_sides(tr("Compare two curves").into());
    t.set_undo(tr("Undo").into());
    t.set_on(trc("equalizer", "On").into());
    t.set_off(trc("equalizer", "Off").into());
    t.set_power(tr("Equalizer").into());
    t.set_curve(tr("Equalizer curve").into());
    t.set_simple_hint(tr("Drag the points up and down. A double click puts a point back to zero").into());
    t.set_to_pro(tr("Open in Pro").into());
    t.set_reset(tr("Reset").into());
    t.set_level(tr("Output level").into());
    t.set_headroom(trc("equalizer", "headroom").into());
    t.set_points(tr("Points").into());
    t.set_add(tr("+ Point").into());
    t.set_shape(trc("equalizer", "Shape").into());
    t.set_freq(trc("equalizer", "Frequency").into());
    t.set_gain(trc("equalizer", "Gain").into());
    t.set_width(trc("equalizer", "Width Q").into());
    t.set_listen(trc("equalizer", "Listen").into());
    t.set_remove(tr("Delete").into());
    t.set_no_points(tr("No points. Double-click the graph to add one.").into());
    t.set_pro_hint(tr("Double click: new point · wheel: width · Shift: finer").into());
    t.set_import(tr("Import AutoEq…").into());
}

pub fn run() -> anyhow::Result<()> {
    let store = Store::load();
    let lang = kvarts_config::i18n::ui_lang(store.get("locale.lang").as_ref().and_then(|v| v.as_str()));
    kvarts_config::i18n::set_lang(&lang);
    let ui = MainWindow::new()?;
    // the panel finds the desktop file, and so the icon and the name, by this
    slint::set_xdg_app_id("kvarts-equalizer")?;
    apply_theme(&ui);
    apply_strings(&ui);
    let doc = Doc::load();
    let weak = ui.as_weak();
    let app = Rc::new(App {
        ui: ui.as_weak(),
        words: Words { comma: lang.starts_with("ru") },
        feed: Feed::new(move |ok| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<Eq>().invoke_engine_answered(ok));
        }),
        doc: RefCell::new(doc),
        undo: Default::default(),
        last: Default::default(),
        selected: Cell::new(0),
        solo: Cell::new(false),
        notice: Default::default(),
        broken: Cell::new(false),
        points: Rc::new(VecModel::default()),
        chips: Rc::new(VecModel::default()),
        stamp: Cell::new(stamp()),
        ears: Default::default(),
        heard_at: Cell::new(Instant::now()),
    });
    wire(&app, &ui);
    app.refresh();
    // the filter may have been stopped or never started
    if app.doc.borrow().on {
        app.feed.send(&app.doc.borrow(), None);
    }
    app.listen_along();

    read_outputs(ui.as_weak());
    // the default device changes as headphones come and go
    let mut watch = spawn_child("pw-metadata", &["-m", "0", "default.audio.sink"]);
    if let Some(child) = &mut watch {
        each_line(child, ui.as_weak(), |q, l| {
            if l.starts_with("update:") {
                q.invoke_list_outputs();
            }
        });
    }

    let timer = slint::Timer::default();
    {
        let app = app.clone();
        timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || app.tick());
    }
    ui.run()?;

    // a band listened to alone is not left so
    if app.solo.replace(false) {
        app.feed.send(&app.doc.borrow(), None);
    }
    for mut child in watch.into_iter().chain(app.ears.borrow_mut().take().map(|e| e.1)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_numbers_are_read_in_both_ways_of_writing() {
        let w = Words { comma: true };
        assert_eq!(w.read("2,4 кГц"), Some(2400.0));
        assert_eq!(w.read("1.5k"), Some(1500.0));
        assert_eq!(w.read("−3,5 дБ"), Some(-3.5));
        assert_eq!(w.read("+6"), Some(6.0));
        assert_eq!(w.read("loud"), None);
    }

    #[test]
    fn the_graph_maps_both_ways_and_paths_are_closed() {
        assert!((freq_at(x_of(440.0)) - 440.0).abs() < 1e-9);
        assert!((db_at(y_of(-4.5, 12.0), 12.0) + 4.5).abs() < 1e-9);
        assert_eq!(area(&[(0.0, 0.5), (1.0, 0.0)]), "M0.0 500.0 L1000.0 0.0 L1000.0 1000 L0.0 1000 Z");
        assert_eq!(dashed(&[(0.0, 0.5), (0.1, 0.5), (0.2, 0.5), (0.3, 0.5)]), "M0.0 500.0 L100.0 500.0 M300.0 500.0");
    }
}
