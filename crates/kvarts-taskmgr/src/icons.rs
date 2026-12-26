//! Which icon a process gets. A window's own desktop id or icon file (from kvarts-wmd) wins; otherwise the
//! program's name is looked up in the installed .desktop files (by file id, `Exec` program or
//! `StartupWMClass`), and failing that the name itself is tried as an icon name. Names become files through
//! `kvarts-ctl icon`, the same lookup the shell uses, asked once per new name and remembered.
use crate::procs::Sample;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

/// what a window tells about its owner: desktop id or class, and an icon file when it has no .desktop
#[derive(Clone, Default)]
pub struct WinInfo {
    pub app: String,
    pub icon: String,
}

/// lower-cased id / program / window class -> the `Icon=` value
pub struct Catalog(HashMap<String, String>);

/// the program an `Exec=` line runs, lower-cased (the shared reader of .desktop files skips `env VAR=x`)
fn exec_program(exec: &str) -> Option<String> {
    kvarts_config::desktop::exec_program(exec).map(|p| p.to_lowercase())
}

#[cfg(test)]
fn parse_desktop(id: &str, text: &str, into: &mut HashMap<String, String>) {
    add_entry(id, &kvarts_config::desktop::Keys::parse(text), into);
}

fn add_entry(id: &str, k: &kvarts_config::desktop::Keys, into: &mut HashMap<String, String>) {
    let icon = k.get("Icon").map(str::to_owned);
    let exec = k.get("Exec").and_then(exec_program);
    let wm = k.get("StartupWMClass").map(str::to_lowercase);
    let hidden = k.yes("NoDisplay") || k.yes("Hidden");
    let Some(icon) = icon.filter(|i| !i.is_empty()) else { return };
    // a hidden entry still names an icon, but never overrides a visible one
    let mut put = |k: String| {
        if !hidden || !into.contains_key(&k) {
            into.entry(k).or_insert_with(|| icon.clone());
        }
    };
    put(id.trim_end_matches(".desktop").to_lowercase());
    if let Some(e) = exec {
        put(e);
    }
    if let Some(w) = wm {
        put(w);
    }
}

impl Catalog {
    pub fn load() -> Catalog {
        let mut map = HashMap::new();
        let mut apps = kvarts_config::desktop::applications("");
        // the visible entries first: a hidden one only fills what they leave
        apps.sort_by_key(|a| a.hidden || a.no_display);
        for a in &apps {
            add_entry(&a.id, &a.keys, &mut map);
        }
        Catalog(map)
    }

    fn get(&self, key: &str) -> Option<&String> {
        self.0.get(&key.trim_end_matches(".desktop").to_lowercase())
    }
}

/// the program a command line starts: the file name of its first word
fn exe_of(cmd: &str) -> String {
    let first = cmd.split_whitespace().next().unwrap_or("");
    first.rsplit('/').next().unwrap_or("").to_lowercase()
}

pub struct Icons {
    catalog: Catalog,
    /// `Icon=` value -> file; `None` when the lookup found nothing
    files: HashMap<String, Option<String>>,
    /// comm + program -> `Icon=` value, so the 500 processes are not analysed again every second
    by_key: HashMap<String, Option<String>>,
}

impl Icons {
    pub fn new() -> Icons {
        Icons { catalog: Catalog::load(), files: HashMap::new(), by_key: HashMap::new() }
    }

    /// pid -> icon file, for the processes that have one
    pub fn for_frame(&mut self, samples: &[Sample], wins: &HashMap<u32, WinInfo>) -> HashMap<u32, String> {
        // pass 1: the icon value of each process
        let mut value: HashMap<u32, String> = HashMap::new();
        for s in samples {
            let v = match wins.get(&s.p.pid) {
                Some(w) if !w.icon.is_empty() => Some(w.icon.clone()),
                Some(w) if let Some(i) = self.catalog.get(&w.app) => Some(i.clone()),
                _ => {
                    let exe = exe_of(&s.p.cmd);
                    let key = format!("{}\t{}", s.p.name, exe);
                    let catalog = &self.catalog;
                    self.by_key
                        .entry(key)
                        .or_insert_with(|| {
                            // Only resolve icons known from .desktop files (not 200+ background daemons that have no icon)
                            [&exe, &s.p.name.to_lowercase()].iter().find_map(|k| catalog.get(k).cloned())
                        })
                        .clone()
                }
            };
            if let Some(v) = v {
                value.insert(s.p.pid, v);
            }
        }
        // pass 2: names the disk has not been asked about yet, in one call
        let unknown: HashSet<&String> = value.values().filter(|v| !v.starts_with('/') && !self.files.contains_key(*v)).collect();
        if !unknown.is_empty() {
            let names: Vec<&str> = unknown.iter().map(|s| s.as_str()).collect();
            let found = ask_ctl(&names);
            for n in names {
                self.files.insert(n.to_string(), found.get(n).cloned());
            }
        }
        value
            .into_iter()
            .filter_map(|(pid, v)| {
                let path = if v.starts_with('/') { Some(v) } else { self.files.get(&v).cloned().flatten() }?;
                // only what the toolkit can draw; Path::exists is cheap and keeps a vanished file out
                (matches!(Path::new(&path).extension().and_then(|e| e.to_str()), Some("svg" | "png")) && Path::new(&path).exists()).then_some((pid, path))
            })
            .collect()
    }
}

fn ask_ctl(names: &[&str]) -> HashMap<String, String> {
    let Ok(out) = Command::new("kvarts-ctl").arg("icon").args(names).output() else { return HashMap::new() };
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.split_once('\t')).map(|(n, p)| (n.to_string(), p.to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_skips_wrappers_and_paths() {
        assert_eq!(exec_program("/usr/bin/firefox %u").as_deref(), Some("firefox"));
        assert_eq!(exec_program("env GDK_BACKEND=x codium --new-window").as_deref(), Some("codium"));
        assert_eq!(exec_program("%U"), None);
    }

    #[test]
    fn a_desktop_file_is_found_by_id_exec_and_class() {
        let mut m = HashMap::new();
        parse_desktop("org.foo.Bar.desktop", "[Desktop Entry]\nExec=/opt/bar/barbin --x\nIcon=bar-icon\nStartupWMClass=BarClass\n[Desktop Action x]\nIcon=other\n", &mut m);
        let c = Catalog(m);
        for k in ["org.foo.bar", "barbin", "BarClass", "org.foo.Bar.desktop"] {
            assert_eq!(c.get(k).map(String::as_str), Some("bar-icon"), "{k}");
        }
    }

    #[test]
    fn a_hidden_entry_does_not_override_a_visible_one() {
        let mut m = HashMap::new();
        parse_desktop("a.desktop", "[Desktop Entry]\nExec=tool\nIcon=good\n", &mut m);
        parse_desktop("b.desktop", "[Desktop Entry]\nExec=tool\nIcon=bad\nNoDisplay=true\n", &mut m);
        assert_eq!(m.get("tool").map(String::as_str), Some("good"));
    }

    #[test]
    fn the_program_is_the_first_word_without_its_path() {
        assert_eq!(exe_of("/usr/lib/firefox/Firefox -contentproc"), "firefox");
        assert_eq!(exe_of(""), "");
    }
}
