//! The rest of what gets updated on this computer: the packages of the system (pacman) and Flatpak apps. Kvarts' own
//! programs (Files, the task manager, …) are parts of Kvarts and come with it (work.rs).

use crate::{Fail, Updater, time, units};
use kvarts_config::admin::{self, Outcome};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};

const PACMAN: &str = "/usr/bin/pacman";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct System {
    pub checked: u64,
    pub repo: Vec<String>,
    pub flatpak: Vec<String>,
    /// from the AUR: only listed, they are built from recipes a person should read first
    pub aur: Vec<String>,
    pub error: Option<Fail>,
    /// the start of KWin that has to end, after KWin or Qt were replaced under it
    pub relogin: Option<String>,
    /// the boot that has to end, after the kernel or the graphics driver were replaced
    pub reboot: Option<String>,
}

/// What a program printed and how it ended; none: it is not installed.
fn ask(program: &str, args: &[&str]) -> Option<(Option<i32>, String, String)> {
    let o = Command::new(program).args(args).stdin(Stdio::null()).output().ok()?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    Some((o.status.code(), text(&o.stdout), text(&o.stderr)))
}

/// The names of `name old -> new` lines; a package the user holds back is not one to update.
fn names(text: &str) -> Vec<String> {
    text.lines().filter(|l| !l.ends_with("[ignored]")).filter_map(|l| l.split_whitespace().next()).map(String::from).collect()
}

/// checkupdates reads the repositories into a list of its own: the one of the system stays as it is.
fn repo() -> Result<Vec<String>, Fail> {
    if !Path::new(PACMAN).exists() {
        return Ok(vec![]);
    }
    match ask("checkupdates", &["--nocolor"]) {
        Some((Some(0), out, _)) => Ok(names(&out)),
        Some((Some(2), ..)) => Ok(vec![]),
        Some((_, _, err)) => Err(Fail::new("offline", err)),
        None => Err(Fail::new("offline", "checkupdates is missing: install pacman-contrib")),
    }
}

fn flatpak() -> Result<Vec<String>, Fail> {
    match ask("flatpak", &["remote-ls", "--updates", "--columns=application"]) {
        Some((Some(0), out, _)) => {
            let mut ids: Vec<String> = out.split_whitespace().map(String::from).collect();
            ids.sort();
            ids.dedup();
            Ok(ids)
        }
        Some((_, _, err)) => Err(Fail::new("offline", err)),
        None => Ok(vec![]),
    }
}

fn aur() -> Vec<String> {
    ["paru", "yay"].iter().find_map(|helper| ask(helper, &["-Qua"])).map_or(vec![], |(_, out, _)| names(&out))
}

/// The versions of `packages` that are installed.
fn versions(packages: &[&str]) -> String {
    ask(PACMAN, &[&["-Q"], packages].concat()).map(|(_, out, _)| out).unwrap_or_default()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// Are the modules of the running kernel still there?
fn kernel_in_place() -> bool {
    Path::new("/usr/lib/modules").join(read("/proc/sys/kernel/osrelease")).join("vmlinuz").exists()
}

fn boot() -> String {
    read("/proc/sys/kernel/random/boot_id")
}

impl System {
    pub fn relogin_needed(&self) -> bool {
        self.relogin.as_ref().is_some_and(|k| *k == units::kwin())
    }

    pub fn reboot_needed(&self) -> bool {
        self.reboot.as_ref().is_some_and(|b| *b == boot())
    }
}

impl Updater {
    /// Looks what can be updated. What went wrong is in the state; what was seen before still stands then.
    pub fn look_system(&mut self) -> Result<(), Fail> {
        let (repo, flatpak) = (repo(), flatpak());
        let s = &mut self.state.system;
        s.error = repo.as_ref().err().or(flatpak.as_ref().err()).cloned();
        if let Ok(found) = repo {
            s.repo = found;
        }
        if let Ok(found) = flatpak {
            s.flatpak = found;
        }
        s.aur = aur();
        s.checked = time();
        self.save()
    }

    /// Updates the whole system and the Flatpak apps.
    pub fn upgrade(&mut self) -> Result<(), Fail> {
        self.look_system()?;
        if let Some(e) = &self.state.system.error {
            return Err(e.clone());
        }
        if self.state.system.repo.is_empty() && self.state.system.flatpak.is_empty() {
            return Err(Fail::new("none", "The system and the apps are up to date."));
        }
        // an update of Kvarts that broke off must not be forgotten
        let before = self.state.run.take();
        let done = self.upgrade_found();
        self.state.run = before;
        // what is still to do, whether or not all of it went through
        let looked = self.look_system();
        done.and(looked)
    }

    fn upgrade_found(&mut self) -> Result<(), Fail> {
        let version = self.installed().unwrap_or_default().version;
        // never -y without -u, and never -u for some of it: half updated, Arch breaks
        if !self.state.system.repo.is_empty() {
            self.phase("system", &version, &version)?;
            if Path::new("/var/lib/pacman/db.lck").exists() {
                return Err(Fail::new("locked", ""));
            }
            let (shell, driver, kernel) = (versions(&["kwin", "qt6-base"]), versions(&["nvidia-utils"]), kernel_in_place());
            let done = admin::run(PACMAN, &["-Syu", "--noconfirm"]);
            // also after a failure: a part may be replaced by then
            if versions(&["kwin", "qt6-base"]) != shell {
                self.state.system.relogin = Some(units::kwin()).filter(|k| !k.is_empty());
            }
            if versions(&["nvidia-utils"]) != driver || kernel && !kernel_in_place() {
                self.state.system.reboot = Some(boot());
            }
            match done {
                Outcome::Done => {}
                Outcome::Refused => return Err(Fail::new("refused", "")),
                Outcome::Failed(said) => return Err(Fail::new("upgrade", tail(&said))),
            }
        }
        if !self.state.system.flatpak.is_empty() {
            self.phase("apps", &version, &version)?;
            match ask("flatpak", &["update", "-y", "--noninteractive"]) {
                Some((Some(0), ..)) => {}
                Some((_, _, err)) => return Err(Fail::new("apps", tail(&err))),
                None => return Err(Fail::new("apps", "flatpak is gone")),
            }
        }
        Ok(())
    }
}

/// The end of what a program said: that is where it says why.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(8)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_back_packages_are_left_out() {
        assert_eq!(names("linux 6.1-1 -> 6.2-1\nmesa 1-1 -> 2-1 [ignored]\n\nqt6-base 6.1 -> 6.2"), ["linux", "qt6-base"]);
    }

    #[test]
    fn only_the_end_of_a_long_answer_is_kept() {
        let long: Vec<String> = (0..20).map(|n| n.to_string()).collect();
        assert_eq!(tail(&long.join("\n")), long[12..].join("\n"));
        assert_eq!(tail("one"), "one");
    }
}
