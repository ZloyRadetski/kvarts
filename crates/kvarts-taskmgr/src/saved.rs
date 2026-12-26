//! What the window remembers between launches. Runtime state, not a setting: it lives in
//! `$XDG_STATE_HOME/kvarts/taskmgr.toml` (`$KVARTS_STATE_DIR` in tests and dev sessions).
use crate::{INTERVALS, MainWindow, State, WINDOWS};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// column names in the file, in the order of the column menu
const DETAILS: [&str; 11] = ["pid", "status", "user", "threads", "cpu", "memory", "disk", "priority", "gpu", "gpu-memory", "command"];
const PROCESSES: [&str; 6] = ["pid", "cpu", "memory", "disk", "gpu", "gpu-memory"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "kebab-case")]
pub struct Saved {
    /// 3 is the first page. The old name of the key was `tab`: a window that has never shown that page opens on it
    #[serde(rename = "page")]
    pub tab: i32,
    pub dsort: (i32, bool),
    pub psort: (i32, bool),
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    pub interval_ms: u64,
    pub window_s: u64,
    pub hidden_details: Vec<String>,
    pub hidden_processes: Vec<String>,
}

impl Default for Saved {
    fn default() -> Saved {
        Saved { tab: 3, dsort: (5, true), psort: (2, true), width: 0.0, height: 0.0, maximized: false, interval_ms: 1000, window_s: WINDOWS[0], hidden_details: vec![], hidden_processes: vec![] }
    }
}

impl Saved {
    /// a file edited by hand or left by another version must not index out of a table
    fn sane(mut self) -> Saved {
        let d = Saved::default();
        if !(0..=3).contains(&self.tab) {
            self.tab = d.tab;
        }
        if !(0..=11).contains(&self.dsort.0) {
            self.dsort = d.dsort;
        }
        if !(0..=6).contains(&self.psort.0) {
            self.psort = d.psort;
        }
        if !INTERVALS.contains(&self.interval_ms) {
            self.interval_ms = d.interval_ms;
        }
        if !WINDOWS.contains(&self.window_s) {
            self.window_s = d.window_s;
        }
        self
    }
}

fn path() -> PathBuf {
    let dir = std::env::var_os("KVARTS_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state")).join("kvarts")
    });
    dir.join("taskmgr.toml")
}

fn parse(text: &str) -> Saved {
    toml::from_str::<Saved>(text).unwrap_or_default().sane()
}

pub fn load() -> Saved {
    parse(&std::fs::read_to_string(path()).unwrap_or_default())
}

fn write(s: &Saved) {
    let p = path();
    let Ok(text) = toml::to_string(s) else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // write and rename, so a reader never sees half a file
    let tmp = p.with_extension("toml.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

/// which columns of a table are on, by their place in the column menu
pub fn shown(s: &Saved, details: bool) -> Vec<bool> {
    let (all, hidden): (&[&str], _) = if details { (&DETAILS, &s.hidden_details) } else { (&PROCESSES, &s.hidden_processes) };
    all.iter().map(|c| !hidden.iter().any(|h| h == c)).collect()
}

fn set_columns(ui: &MainWindow, s: &Saved) {
    // the window counts Details columns from 1: 0 is the name, which stays
    let details: Vec<bool> = std::iter::once(true).chain(shown(s, true)).collect();
    ui.set_dcols(ModelRc::new(VecModel::from(details)));
    ui.set_pcols(ModelRc::new(VecModel::from(shown(s, false))));
}

pub fn toggle(ui: &MainWindow, st: &mut State, details: bool, i: usize) {
    let (all, hidden): (&[&str], _) = if details { (&DETAILS, &mut st.saved.hidden_details) } else { (&PROCESSES, &mut st.saved.hidden_processes) };
    let Some(name) = all.get(i) else { return };
    match hidden.iter().position(|h| h == name) {
        Some(at) => {
            hidden.remove(at);
        }
        None => hidden.push(name.to_string()),
    }
    set_columns(ui, &st.saved);
    write(&st.saved);
}

pub fn restore(ui: &MainWindow, s: &Saved) {
    ui.set_tab(s.tab);
    ui.set_interval(INTERVALS.iter().position(|i| *i == s.interval_ms).unwrap_or(1) as i32);
    ui.set_window_choice(WINDOWS.iter().position(|w| *w == s.window_s).unwrap_or(0) as i32);
    set_columns(ui, s);
    if s.width >= 820.0 && s.height >= 600.0 {
        ui.window().set_size(slint::LogicalSize::new(s.width, s.height));
    }
    if s.maximized {
        ui.window().set_maximized(true);
    }
}

/// write the file if anything it holds has changed
pub fn keep(ui: &MainWindow, st: &mut State) {
    let mut s = st.saved.clone();
    s.tab = ui.get_tab();
    s.dsort = st.dsort;
    s.psort = st.psort;
    s.interval_ms = st.ctl.interval_ms.load(Ordering::Relaxed);
    s.window_s = st.window_s;
    let w = ui.window();
    s.maximized = w.is_maximized();
    // the size to come back to is the one outside of maximised
    let size = w.size().to_logical(w.scale_factor());
    if !s.maximized && size.width >= 820.0 && size.height >= 600.0 {
        (s.width, s.height) = (size.width.round(), size.height.round());
    }
    if s != st.saved {
        write(&s);
        st.saved = s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_or_strange_file_gives_the_defaults() {
        assert_eq!(parse("not toml ["), Saved::default());
        let s = parse("page = 9\npsort = [40, false]\ninterval-ms = 7\nwidth = 900.0\n");
        assert_eq!((s.tab, s.psort, s.interval_ms, s.width), (3, (2, true), 1000, 900.0));
        assert_eq!((parse("page = 1\n").tab, parse("tab = 0\n").tab), (1, 3));
    }

    #[test]
    fn hidden_columns_are_named() {
        let s = parse("hidden-details = [\"user\", \"command\"]\n");
        let on = shown(&s, true);
        assert!(!on[2] && !on[10] && on[0]);
        assert!(shown(&s, false).iter().all(|c| *c));
    }
}
