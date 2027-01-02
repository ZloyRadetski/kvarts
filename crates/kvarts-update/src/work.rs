//! Installing a build, and taking it back when the session does not survive it.

use crate::builds::{self, Effect};
use crate::{packages, Fail, Login, Outcome, Run, State, Updater, copy, percent, time, units};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const UNIT: &str = "kvarts-update-work";
/// session/install.sh: the password was refused, and nothing was touched
const REFUSED: i32 = 77;

/// Has it done by a unit of its own, which outlives the window that asked and the restart of the shell, and waits.
pub fn ask(what: &[&str]) -> Result<(), Fail> {
    let u = Updater::view();
    if u.busy() {
        return Err(Fail::new("busy", "An update is running already."));
    }
    let ticket = format!("{}-{}", time(), std::process::id());
    let me = std::env::current_exe()?;
    let mut run = Command::new("systemd-run");
    run.args(["--user", "--quiet", "--collect", "--unit", UNIT]);
    // its environment is the one of the user's systemd, which may know less than this program does
    for name in ["PATH", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "KVARTS_CONFIG_DIR", "KVARTS_STATE_DIR", "LANG"] {
        if std::env::var_os(name).is_some() {
            run.args(["-E", name]);
        }
    }
    let started = run.arg("--").arg(&me).args(["work", &ticket]).args(what).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !started {
        // no systemd of the user (a rescue shell): then right here
        work(&ticket, what)?;
    }
    let mut shown = String::new();
    let mut idle: Option<Instant> = None;
    loop {
        let u = Updater::view();
        if let Some(o) = u.state.outcome.as_ref().filter(|o| o.ticket == ticket) {
            println!();
            return finish(o, u.login_needed());
        }
        if u.busy() {
            idle = None;
        } else if idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(10) {
            return Err(Fail::new("broken", format!("The update stopped without a result. See: journalctl --user -u {UNIT}")));
        }
        if let Some(r) = &u.state.run {
            if r.phase == "download" {
                percent(r.percent);
            } else if r.phase != shown {
                println!("{}", match r.phase.as_str() {
                    "packages" => "\nInstalling the missing packages".into(),
                    "system" => "\nUpdating the system".into(),
                    "apps" => "Updating the Flatpak apps".into(),
                    "install" => format!("\nInstalling {}: this takes a few minutes, the shell restarts at the end", r.to),
                    "watch" => "Looking whether everything runs".into(),
                    _ => format!("Going back to {}", r.from),
                });
            }
            shown = r.phase.clone();
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn finish(o: &Outcome, login: bool) -> Result<(), Fail> {
    if let Some(e) = &o.error {
        let after = if o.restored { format!("\nKvarts {} is in place again.", o.from) } else { String::new() };
        return Err(Fail::new("", format!("{}{after}", e.say())));
    }
    if o.what == "packages" {
        println!("The packages are installed.");
        return Ok(());
    }
    if o.what == "system" {
        println!("The system and the apps are updated.");
        return Ok(());
    }
    println!("Kvarts {} is installed.", o.to);
    if login {
        println!("Log out and in again to finish: the window manager takes its new parts only then.");
    } else if o.effect == Some(Effect::Programs) {
        println!("Programs that are open take the changes when you start them again.");
    }
    Ok(())
}

/// The work itself; its result goes into the state, for whoever asks.
pub fn work(ticket: &str, what: &[&str]) -> Result<(), Fail> {
    let mut u = Updater::hold()?;
    let from = u.installed().unwrap_or_default().version;
    let done = match what {
        ["apply"] => u.apply(&from),
        ["rollback", rest @ ..] => u.go_back(rest.contains(&"--with-settings")),
        ["system"] => u.upgrade().map(|()| (from.clone(), Effect::Live)).map_err(untouched),
        ["packages"] => u.equip(&packages::missing(), &from, &from).map(|()| (from.clone(), Effect::Live)).map_err(untouched),
        _ => Err(Fail::new("usage", "unknown work")).map_err(|e| (e, false)),
    };
    let mut o = Outcome { ticket: ticket.into(), what: what.first().copied().unwrap_or_default().into(), time: time(), from, to: String::new(), effect: None, error: None, restored: false };
    match done {
        Ok((to, effect)) => (o.to, o.effect) = (to, Some(effect)),
        Err((e, restored)) => {
            eprintln!("{}: {}", e.code, e.text);
            (o.error, o.restored) = (Some(e), restored);
        }
    }
    u.state.outcome = Some(o);
    u.save()
}

/// the error, and whether the version before is in place again
type Undone = (Fail, bool);

fn untouched(e: impl Into<Fail>) -> Undone {
    (e.into(), false)
}

impl Updater {
    fn apply(&mut self, from: &str) -> Result<(String, Effect), Undone> {
        let to = self.get(&|_| ()).map_err(untouched)?.version;
        self.equip(&packages::missing_for(&self.build(&to)), from, &to).map_err(untouched)?;
        builds::fits(&self.build(&to)).map_err(untouched)?;
        let effect = builds::effect(&self.build(from), &self.build(&to));
        // files half replaced by an update that broke off are no state to keep: its own copy of the settings stands
        let whole = self.state.run.is_none();
        let services = units::known(units::running(), &self.build(&to));
        if whole {
            self.keep_settings(from).map_err(untouched)?;
        }
        self.note_login(from);
        self.phase("install", from, &to).map_err(untouched)?;
        let wrong = match self.install(&to, false) {
            Ok(()) => {
                self.phase("watch", from, &to).map_err(untouched)?;
                units::healthy(&services).err().map(|id| Fail::new("unhealthy", format!("After the update this did not run: {id}")))
            }
            Err(e) if e.code == "refused" && whole => {
                self.state.run = None;
                let _ = self.save();
                return Err((e, false));
            }
            Err(e) => Some(e),
        };
        if let Some(e) = wrong {
            if !self.ready(from) {
                return Err((Fail::new(&e.code, format!("{}\nThere is no copy of {from} to go back to.", e.text)), false));
            }
            let back = self.phase("rollback", from, &to).and_then(|()| self.install(from, true)).and_then(|()| self.give_settings(from));
            if back.is_ok() {
                self.state.run = None;
                let _ = self.save();
            }
            return Err((e, back.is_ok()));
        }
        self.state.run = None;
        self.state.previous = Some(from.into());
        self.tidy();
        Ok((to, effect))
    }

    /// Has pacman install what is missing.
    fn equip(&mut self, missing: &[String], from: &str, to: &str) -> Result<(), Fail> {
        if missing.is_empty() {
            return Ok(());
        }
        let before = self.state.run.take();
        self.phase("packages", from, to)?;
        let done = packages::install(missing);
        self.state.run = before;
        self.save()?;
        done
    }

    fn go_back(&mut self, with_settings: bool) -> Result<(String, Effect), Undone> {
        let to = self.way_back().ok_or_else(|| untouched(Fail::new("none", "There is no version to go back to.")))?;
        let from = self.state.run.as_ref().filter(|r| r.broke()).map(|r| r.to.clone());
        let from = from.or(self.installed().map(|r| r.version)).unwrap_or_default();
        let effect = builds::effect(&self.build(&from), &self.build(&to));
        self.note_login(&from);
        // the names are those of the update: back is to the one it came from
        let before = self.state.run.clone();
        self.phase("rollback", &to, &from).map_err(untouched)?;
        // its programs may need the libraries of an older system, but it is the only other one there is
        if let Err(e) = self.install(&to, before.is_some()) {
            if e.code == "refused" {
                self.state.run = before;
                let _ = self.save();
            }
            return Err((e, false));
        }
        if with_settings {
            self.give_settings(&to).map_err(untouched)?;
        }
        self.state.run = None;
        self.state.previous = None;
        self.tidy();
        Ok((to, effect))
    }

    pub fn phase(&mut self, phase: &str, from: &str, to: &str) -> Result<(), Fail> {
        self.state.run = Some(Run { phase: phase.into(), percent: 0, from: from.into(), to: to.into() });
        self.save()
    }

    /// Remembers what the running KWin was started with, before the files under it change.
    fn note_login(&mut self, from: &str) {
        let kwin = units::kwin();
        self.state.login = match self.state.login.take() {
            _ if kwin.is_empty() => None,
            Some(l) if l.kwin == kwin => Some(l),
            _ => Some(Login { kwin, version: from.into() }),
        };
    }

    /// Runs the install of a build. `anyway`: go on without the system files if the password is refused.
    fn install(&self, version: &str, anyway: bool) -> Result<(), Fail> {
        let log = std::fs::File::create(self.dir.join("install.log"))?;
        let mut c = Command::new("bash");
        c.arg(self.build(version).join("session/install.sh")).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
        // settings of a developer's shell would leave parts out
        c.env_remove("KVARTS_PREBUILT").env_remove("KVARTS_NO_ROOT");
        if anyway {
            c.env("KVARTS_ROOT_OPTIONAL", "1");
        }
        let status = c.status()?;
        match status.code() {
            Some(0) => Ok(()),
            Some(REFUSED) => Err(Fail::new("refused", "")),
            _ => {
                let text = std::fs::read_to_string(self.dir.join("install.log")).unwrap_or_default();
                let tail: Vec<&str> = text.lines().rev().take(5).collect();
                Err(Fail::new("install", format!("The installation failed.\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n"))))
            }
        }
    }

    /// The settings and the list of switched-off packages, as `version` leaves them.
    fn keep_settings(&self, version: &str) -> Result<(), Fail> {
        let to = self.dir.join("settings").join(version);
        let (config, off) = (kvarts_config::store::config_dir(), kvarts_config::disabled::path());
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(&to)?;
        if config.is_dir() {
            copy(&config, &to.join("config"))?;
        }
        if off.is_file() {
            std::fs::copy(off, to.join("disabled.toml"))?;
        }
        Ok(())
    }

    /// Puts them back. The present ones are kept as settings/replaced.
    fn give_settings(&self, version: &str) -> Result<(), Fail> {
        let kept = self.dir.join("settings").join(version);
        if !kept.join("config").is_dir() {
            return Ok(());
        }
        // it would write its own over them
        let session = units::active("kvarts-configd.service");
        if session {
            units::stop("kvarts-configd.service");
        }
        let given = (|| {
            let (config, off) = (kvarts_config::store::config_dir(), kvarts_config::disabled::path());
            if config.is_dir() {
                copy(&config, &self.dir.join("settings/replaced/config"))?;
            }
            swap_contents(&kept.join("config"), &config)?;
            let kept = kept.join("disabled.toml");
            if kept.is_file() { std::fs::copy(kept, off).map(|_| ())? } else if off.exists() { std::fs::remove_file(off)? }
            Ok(())
        })();
        if session {
            units::start("kvarts-configd.service");
        }
        given
    }

    /// Two builds stay (and the one KWin runs parts of, until the next login), with the settings that belong to them.
    fn tidy(&mut self) {
        let is = self.installed().map(|r| r.version).unwrap_or_default();
        let State { previous, login, found, .. } = &self.state;
        let mut keep = vec![is.as_str()];
        keep.extend(previous.as_deref());
        keep.extend(login.as_ref().map(|l| l.version.as_str()));
        keep.extend(found.as_ref().map(|d| d.version.as_str()));
        builds::prune(&self.dir.join("builds"), &keep);
        keep.push("replaced");
        builds::prune(&self.dir.join("settings"), &keep);
    }
}

/// The folder itself stays: it may be a link to where the user keeps their settings.
fn swap_contents(from: &Path, to: &Path) -> Result<(), Fail> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(to)?.flatten() {
        if e.file_type()?.is_dir() { std::fs::remove_dir_all(e.path())? } else { std::fs::remove_file(e.path())? }
    }
    if Command::new("cp").args(["-aT", "--"]).arg(from.join(".")).arg(to).status()?.success() {
        Ok(())
    } else {
        Err(Fail::new("disk", format!("{} could not be restored", to.display())))
    }
}
