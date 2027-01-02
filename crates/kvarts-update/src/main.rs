//! kvarts-update: updates of Kvarts (docs/UPDATES.md). There is no daemon: a timer runs `check` once a day, and an update
//! is installed only when a person asks for it.

mod builds;
mod notice;
mod packages;
mod source;
mod system;
mod units;
mod work;

use builds::Effect;
use kvarts_config::release::{Release, Version};
use serde::{Deserialize, Serialize};
use source::Description;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HELP: &str = "kvarts-update: updates of Kvarts

  check                      look for new versions now: Kvarts, the system, Flatpak apps
  get                        download and check it, install nothing
  apply                      install it (downloads it first if needed)
  rollback [--with-settings] go back to the version before; --with-settings also brings back
                             the settings as they were before the update
  cancel                     stop a download
  system                     update the whole system (pacman -Syu) and the Flatpak apps (asks for the password)
  packages                   the packages that Kvarts needs and this computer lacks
  packages install           install them (asks for the password)
  status [--json]            what is installed, what is new, and whether a new login is needed";

/// `code` is for programs (Settings translates it), `text` tells more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fail {
    pub code: String,
    pub text: String,
}

impl Fail {
    pub fn new(code: &str, text: impl Into<String>) -> Fail {
        Fail { code: code.into(), text: text.into() }
    }

    /// what a person reads on the command line
    fn say(&self) -> String {
        let t = &self.text;
        match self.code.as_str() {
            "network" => format!("GitHub could not be reached: {t}"),
            "checksum" => "The download is damaged. Nothing was installed.".into(),
            "canceled" => "Canceled.".into(),
            "locked" => "pacman is busy with something else. Try again when it is done.".into(),
            "packages" => format!("The packages could not be installed. Update the system (sudo pacman -Syu) and try again.\n{t}"),
            "system" => format!("This version needs a newer system. Update it first (sudo pacman -Syu).\n{t}"),
            "offline" => format!("The lists of updates could not be read.\n{t}"),
            "upgrade" => format!("The system could not be updated. Run sudo pacman -Syu in a terminal to see why.\n{t}"),
            "apps" => format!("The Flatpak apps could not be updated.\n{t}"),
            "space" => format!("There is not enough free space: {t}."),
            "refused" => "The password was not given. Nothing was changed.".into(),
            _ => t.clone(),
        }
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        Fail::new("disk", e.to_string())
    }
}

impl From<kvarts_config::net::Fail> for Fail {
    fn from(e: kvarts_config::net::Fail) -> Fail {
        use kvarts_config::net::Fail::*;
        let text = match &e {
            Network(t) | Disk(t) => t.clone(),
            other => other.to_string(),
        };
        Fail::new(e.code(), text)
    }
}

/// What is going on, or was when the computer lost power.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    /// download, packages (pacman installs what is missing), install (files are being replaced), watch (do the services stay up), rollback,
    /// system (pacman updates everything), apps (Flatpak does)
    pub phase: String,
    pub percent: u8,
    pub from: String,
    pub to: String,
}

impl Run {
    /// did it stop in the middle of replacing files?
    fn broke(&self) -> bool {
        !matches!(self.phase.as_str(), "download" | "packages" | "system" | "apps")
    }
}

/// How the last work ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// tells the one who asked that this is the answer
    pub ticket: String,
    /// apply, rollback, packages, system
    #[serde(default)]
    pub what: String,
    pub time: u64,
    pub from: String,
    pub to: String,
    pub effect: Option<Effect>,
    /// also set when an update was taken back by itself: `code` is "unhealthy" or "install" then
    pub error: Option<Fail>,
    /// is the version before in place again after an error?
    pub restored: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Login {
    /// the start of KWin this is about
    pub kwin: String,
    /// the version it started with
    pub version: String,
}

/// What a notification was shown about: each thing is told once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    pub version: String,
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub checked: u64,
    pub error: Option<Fail>,
    pub found: Option<Description>,
    /// where `rollback` goes
    pub previous: Option<String>,
    pub run: Option<Run>,
    pub outcome: Option<Outcome>,
    pub login: Option<Login>,
    pub told: Told,
    pub system: system::System,
}

pub struct Updater {
    dir: PathBuf,
    pub state: State,
    _lock: Option<std::fs::File>,
}

pub fn time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Updater {
    /// Only to look.
    fn view() -> Updater {
        let mut u = Updater::load();
        if !u.busy() {
            u.settle(Release::installed());
        }
        u
    }

    /// The computer went off after the last file was in place: nothing is left to do, it only was not written down.
    fn settle(&mut self, is: Option<Release>) {
        let Some((run, is)) = self.state.run.clone().zip(is) else { return };
        match run.phase.as_str() {
            "install" | "watch" if is.version == run.to => (self.state.run, self.state.previous) = (None, Some(run.from)),
            "rollback" if is.version == run.from => self.state.run = None,
            "download" | "packages" | "system" | "apps" => self.state.run = None,
            _ => {}
        }
    }

    fn load() -> Updater {
        let dir = kvarts_config::disabled::state_dir().join("update");
        let state = std::fs::read_to_string(dir.join("state.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Updater { dir, state, _lock: None }
    }

    /// To change something: one at a time.
    fn hold() -> Result<Updater, Fail> {
        let dir = Updater::load().dir;
        std::fs::create_dir_all(&dir)?;
        let lock = std::fs::File::create(dir.join("lock"))?;
        // somebody who only looks holds it for an instant
        for i in 0.. {
            match lock.try_lock() {
                Ok(()) => break,
                Err(_) if i < 20 => std::thread::sleep(Duration::from_millis(100)),
                Err(_) => return Err(Fail::new("busy", "An update is running already.")),
            }
        }
        // read after the lock: the one before may have written until now
        let mut u = Updater { _lock: Some(lock), ..Updater::load() };
        u.settle(Release::installed());
        Ok(u)
    }

    /// Is somebody at work?
    fn busy(&self) -> bool {
        std::fs::File::open(self.dir.join("lock")).is_ok_and(|f| f.try_lock().is_err())
    }

    fn save(&self) -> Result<(), Fail> {
        let text = serde_json::to_string(&self.state).unwrap_or_default();
        let tmp = self.dir.join("state.json.new");
        std::fs::write(&tmp, text)?;
        Ok(std::fs::rename(&tmp, self.dir.join("state.json"))?)
    }

    pub fn build(&self, version: &str) -> PathBuf {
        self.dir.join("builds").join(version)
    }

    fn ready(&self, version: &str) -> bool {
        self.build(version).join("release.toml").is_file()
    }

    /// What is installed. After an update that broke off there is no release.toml: then it is the version it came from.
    fn installed(&self) -> Option<Release> {
        Release::installed().or_else(|| {
            let run = self.state.run.as_ref().filter(|r| r.broke())?;
            Some(Release { version: run.from.clone(), how: "release".into(), ..Default::default() })
        })
    }

    /// The installed version, when it is one that this program may replace.
    fn own(&self) -> Result<Version, Fail> {
        let is = self.installed().ok_or_else(|| Fail::new("broken", "The last installation did not finish. Run install.sh again."))?;
        match is.how.as_str() {
            // from the sources: a finished build takes its place, and the copy session/install.sh kept is the way back
            "release" | "source" => Version::parse(&is.version).ok_or_else(|| Fail::new("broken", format!("unknown version {}", is.version))),
            "pacman" => Err(Fail::new("pacman", "Kvarts was installed by pacman, which updates it too.")),
            _ => Err(Fail::new("broken", "It is not known how Kvarts was installed. Run install.sh again.")),
        }
    }

    fn check(&mut self) -> Result<(), Fail> {
        let is = self.installed().unwrap_or_default();
        let own = Version::parse(&is.version).ok_or_else(|| Fail::new("broken", "It is not known which version is installed. Run install.sh again."))?;
        // whoever runs an early version gets the next one too
        let early = own.is_early() || kvarts_config::Store::load().get_bool("updates.early", false);
        let found = source::find(own, early, &self.dir);
        self.state.checked = time();
        self.state.error = found.as_ref().err().cloned();
        // without an answer, what was found before still stands
        if let Ok(f) = &found {
            self.state.found = f.clone();
        }
        self.save()?;
        found.map(|_| ())
    }

    /// The new version, if the last look found one.
    fn found(&self) -> Option<&Description> {
        let own = Version::parse(&self.installed()?.version)?;
        self.state.found.as_ref().filter(|d| Version::parse(&d.version).is_some_and(|v| v > own))
    }

    /// Downloads and unpacks the new version; its folder.
    fn get(&mut self, tell: &dyn Fn(u8)) -> Result<Description, Fail> {
        self.own()?;
        if self.found().is_none_or(|d| !self.ready(&d.version)) {
            self.check()?;
        }
        let d = self.found().cloned().ok_or_else(|| Fail::new("none", "Kvarts is up to date."))?;
        if !self.ready(&d.version) {
            builds::room(&self.dir, d.size)?;
            let from = self.installed().unwrap_or_default().version;
            // what an update that broke off left to do must not be forgotten
            let before = self.state.run.take();
            let cancel = self.dir.join("cancel");
            let _ = std::fs::remove_file(&cancel);
            let archive = self.dir.join("download.tar.zst");
            self.state.run = Some(Run { phase: "download".into(), percent: 0, from, to: d.version.clone() });
            self.save()?;
            let got = source::archive(&d, &archive, || cancel.exists(), |have| {
                let percent = (have * 100 / d.size.max(1)).min(99) as u8;
                if let Some(run) = self.state.run.as_mut().filter(|r| r.percent != percent) {
                    run.percent = percent;
                    let _ = self.save();
                    tell(percent);
                }
            })
            .and_then(|()| builds::unpack(&archive, &d, &self.build(&d.version)));
            let _ = std::fs::remove_file(&archive);
            self.state.run = before;
            self.save()?;
            got?;
        }
        // with packages missing it cannot be told yet
        if packages::missing_for(&self.build(&d.version)).is_empty() {
            builds::fits(&self.build(&d.version))?;
        }
        Ok(d)
    }

    /// The version `rollback` would go to.
    fn way_back(&self) -> Option<String> {
        let broke = self.state.run.as_ref().filter(|r| r.broke()).map(|r| r.from.clone());
        // install.sh may have put the version before in place since
        let before = || self.state.previous.clone().filter(|v| self.installed().is_none_or(|is| is.version != *v));
        broke.or_else(before).filter(|v| self.ready(v))
    }

    /// Does the running KWin still hold parts of another version?
    fn login_needed(&self) -> bool {
        let Some(l) = &self.state.login else { return false };
        let Some(is) = self.installed() else { return false };
        l.version != is.version && l.kwin == units::kwin() && builds::effect(&self.build(&l.version), &self.build(&is.version)) == Effect::Login
    }

    /// What Settings shows.
    fn status(&self) -> serde_json::Value {
        let busy = self.busy();
        let is = self.installed();
        let found = self.found();
        let ready = found.is_some_and(|d| self.ready(&d.version));
        // asked twice a second while something runs: then without what takes long
        let effect = found.zip(is.as_ref()).filter(|_| ready && !busy).map(|(d, is)| builds::effect(&self.build(&is.version), &self.build(&d.version)));
        serde_json::json!({
            "installed": is,
            "blocked": self.own().err(),
            "checked": self.state.checked,
            "error": self.state.error,
            "found": found.map(|d| serde_json::json!({ "version": d.version, "date": d.date, "size": d.size, "notes": { "en": d.notes_en, "ru": d.notes_ru } })),
            "ready": ready,
            "effect": effect,
            "missing": if busy { vec![] } else { packages::missing() },
            "adds": found.filter(|_| ready && !busy).map_or(vec![], |d| packages::missing_for(&self.build(&d.version))),
            "run": self.state.run.as_ref().filter(|_| busy),
            "broken": self.state.run.as_ref().filter(|r| !busy && r.broke()),
            "outcome": self.state.outcome,
            "login": !busy && (self.login_needed() || self.state.system.relogin_needed()),
            "system": self.state.system,
            "reboot": !busy && self.state.system.reboot_needed(),
            "rollback": self.way_back(),
        })
    }
}

fn say_status(u: &Updater) {
    match u.installed() {
        Some(r) => println!("Kvarts {} ({})", r.version, r.how),
        None => println!("It is not known which version is installed."),
    }
    if let Some(r) = u.state.run.as_ref() {
        if u.busy() {
            println!("{} to {}: {}", r.from, r.to, r.phase);
        } else if r.broke() {
            println!("The update from {} to {} broke off. Finish it with `apply`, or go back with `rollback`.", r.from, r.to);
        }
    }
    match u.found() {
        Some(d) => println!("New: {} of {}, {} MiB{}{}\n\n{}", d.version, d.date, d.size >> 20, if u.ready(&d.version) { ", downloaded" } else { "" }, if u.installed().is_some_and(|r| r.how == "source") { "\n`apply` replaces your build from the sources with the finished one; the folder with the sources is not changed." } else { "" }, d.notes_en.trim()),
        None if u.state.checked > 0 && u.state.error.is_none() => println!("Nothing newer was found."),
        None => {}
    }
    let missing = packages::missing();
    if !missing.is_empty() {
        println!("Packages are missing: {}. Install them with: kvarts-update packages install", missing.join(" "));
    }
    if let Some(e) = &u.state.error {
        println!("The last look failed. {}", e.say());
    }
    if let Some(v) = u.way_back() {
        println!("`kvarts-update rollback` goes back to {v}.");
    }
    let s = &u.state.system;
    for (what, list) in [("Packages of the system", &s.repo), ("Flatpak apps", &s.flatpak), ("From the AUR, built in a terminal", &s.aur)] {
        if !list.is_empty() {
            println!("{what} to update ({}): {}", list.len(), list.join(" "));
        }
    }
    if let Some(e) = &s.error {
        println!("{}", e.say());
    }
    if u.login_needed() || s.relogin_needed() {
        println!("Log out and in again: the window manager still runs the parts of another version.");
    }
    if s.reboot_needed() {
        println!("Restart the computer: the kernel or the graphics driver were replaced.");
    }
}

fn percent(p: u8) {
    use std::io::{IsTerminal, Write};
    if std::io::stdout().is_terminal() {
        let mut out = std::io::stdout();
        let _ = write!(out, "\rDownloading… {p}%").and_then(|()| out.flush());
    }
}

fn run(args: &[&str]) -> Result<(), Fail> {
    match args {
        // the timer: an install by pacman is updated elsewhere, but it can lack packages too
        ["check", "--timer"] => {
            let mut u = Updater::hold()?;
            let on = kvarts_config::Store::load().get_bool("updates.check", true);
            if on {
                u.look_system()?;
            }
            let look = on && u.own().is_ok();
            let looked = if look { u.check() } else { Ok(()) };
            u.tell(look)?;
            looked
        }
        ["check"] => {
            let mut u = Updater::hold()?;
            u.look_system()?;
            u.check()?;
            // who asked needs no notification of the answer
            u.state.told.version = u.found().map(|d| d.version.clone()).unwrap_or_default();
            u.save()?;
            say_status(&u);
            Ok(())
        }
        ["get"] => {
            let d = Updater::hold()?.get(&percent)?;
            println!("\nKvarts {} is downloaded and checked. Install it with: kvarts-update apply", d.version);
            let adds = packages::missing_for(&Updater::view().build(&d.version));
            if !adds.is_empty() {
                println!("It will also install the packages: {}", adds.join(" "));
            }
            Ok(())
        }
        ["apply"] => work::ask(&["apply"]),
        ["system"] => work::ask(&["system"]),
        ["rollback"] => work::ask(&["rollback"]),
        ["rollback", "--with-settings"] => work::ask(&["rollback", "--with-settings"]),
        ["packages"] => {
            // only the names go to the output: session/install.sh reads them
            let missing = packages::missing();
            if missing.is_empty() { eprintln!("No package is missing.") } else { println!("{}", missing.join(" ")) }
            Ok(())
        }
        ["packages", "install"] => work::ask(&["packages"]),
        ["notice", what @ ("version" | "packages")] => notice::show(what),
        // the same, away from the program that asked
        ["work", ticket, rest @ ..] => work::work(ticket, rest),
        ["cancel"] => Ok(std::fs::write(Updater::view().dir.join("cancel"), "")?),
        ["status"] => {
            say_status(&Updater::view());
            Ok(())
        }
        ["status", "--json"] => {
            println!("{}", Updater::view().status());
            Ok(())
        }
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(Fail::new("usage", HELP)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(e) = run(&args) {
        eprintln!("{}", e.say());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_update_is_told_from_a_broken_one() {
        let after = |phase: &str, is: Option<&str>| {
            let run = Some(Run { phase: phase.into(), percent: 0, from: "0.2.0".into(), to: "0.3.0".into() });
            let mut u = Updater { dir: "/nowhere".into(), state: State { run, ..Default::default() }, _lock: None };
            u.settle(is.map(|v| Release { version: v.into(), how: "release".into(), ..Default::default() }));
            (u.state.run.is_none(), u.state.previous)
        };
        assert_eq!(after("install", None), (false, None));
        assert_eq!(after("install", Some("0.2.0")), (false, None));
        assert_eq!(after("install", Some("0.3.0")), (true, Some("0.2.0".into())));
        assert_eq!(after("watch", Some("0.3.0")), (true, Some("0.2.0".into())));
        assert_eq!(after("rollback", None), (false, None));
        assert_eq!(after("rollback", Some("0.2.0")), (true, None));
        assert_eq!(after("download", Some("0.2.0")), (true, None));
    }
}

/// Copies a folder with everything in it; `to` appears only when it is whole.
pub fn copy(from: &Path, to: &Path) -> Result<(), Fail> {
    let new = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let ok = std::process::Command::new("cp").args(["-aT", "--"]).arg(from.join(".")).arg(&new).status()?.success();
    if !ok {
        return Err(Fail::new("disk", format!("{} could not be copied", from.display())));
    }
    let _ = std::fs::remove_dir_all(to);
    Ok(std::fs::rename(&new, to)?)
}
