//! The Updates page: shows what `kvarts-update status --json` says and starts its commands. The work itself is done by
//! a unit of its own, so it goes on when this window closes.
use crate::{MainWindow, NoteLine, UpdUi};
use kvarts_config::i18n::{current, fill, tr, trc, trn};
use serde_json::Value as Json;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// what the worker is asked for
enum Do {
    /// read the state now (the page was opened, a command ended)
    Look,
    Run(Vec<&'static str>),
}

/// what the worker found
struct Seen {
    /// none: kvarts-update did not answer
    status: Option<Json>,
    /// a look for a new version is running
    checking: bool,
}

/// The session asks "really?" and then does it.
fn put_question(what: &'static str) {
    std::thread::spawn(move || {
        use kvarts_proto::{SessionCommand, SessionEvent};
        let ask = SessionCommand::Ask { what: what.into() };
        kvarts_ipc::blocking::call("session", &ask, Duration::from_secs(2), |_: SessionEvent| Some(()));
    });
}

pub struct Updates {
    tx: Sender<Do>,
    active: Arc<AtomicBool>,
    ui: Weak<MainWindow>,
}

thread_local! {
    /// the last state, to draw it again in another language
    static SEEN: RefCell<Seen> = const { RefCell::new(Seen { status: None, checking: false }) };
    /// a message the user closed: the `time` of its outcome or look
    static CLOSED: Cell<u64> = const { Cell::new(0) };
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// the one that was installed together with this window
fn program() -> PathBuf {
    let beside = std::env::current_exe().map(|p| p.with_file_name("kvarts-update")).unwrap_or_default();
    if beside.is_file() { beside } else { "kvarts-update".into() }
}

fn status() -> Option<Json> {
    let out = Command::new(program()).args(["status", "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

impl Updates {
    pub fn start(ui: &MainWindow) -> Updates {
        let (tx, rx) = channel::<Do>();
        let active = Arc::new(AtomicBool::new(false));
        let (weak, back, open) = (ui.as_weak(), tx.clone(), active.clone());
        std::thread::spawn(move || {
            let checking = Arc::new(AtomicBool::new(false));
            let mut running = false;
            loop {
                // something runs: follow it; else only what another program may have done meanwhile
                let wait = Duration::from_millis(if running { 500 } else { 30_000 });
                let job = if open.load(Ordering::Relaxed) { rx.recv_timeout(wait) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                match job {
                    Ok(Do::Run(args)) => {
                        let look = args == ["check"];
                        checking.fetch_or(look, Ordering::Relaxed);
                        let (back, checking) = (back.clone(), checking.clone());
                        std::thread::spawn(move || {
                            let _ = Command::new(program()).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                            if look {
                                checking.store(false, Ordering::Relaxed);
                            }
                            let _ = back.send(Do::Look);
                        });
                        // it needs a moment to say that it runs
                        std::thread::sleep(Duration::from_millis(if look { 0 } else { 400 }));
                    }
                    Ok(Do::Look) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let seen = Seen { checking: checking.load(Ordering::Relaxed), status: status() };
                running = seen.checking || seen.status.as_ref().is_some_and(|s| !s["run"].is_null());
                let shown = weak.upgrade_in_event_loop(move |ui| {
                    SEEN.set(seen);
                    draw(&ui);
                });
                if shown.is_err() {
                    return;
                }
            }
        });
        let u = ui.global::<UpdUi>();
        let run = |args: &'static [&'static str]| {
            let tx = tx.clone();
            move || drop(tx.send(Do::Run(args.to_vec())))
        };
        u.on_check(run(&["check"]));
        u.on_update(run(&["apply"]));
        u.on_update_system(run(&["system"]));
        u.on_cancel(run(&["cancel"]));
        u.on_add_packages(run(&["packages", "install"]));
        // the session menu puts the question, as everywhere
        u.on_log_out(|| put_question("logout"));
        u.on_restart(|| put_question("reboot"));
        let weak = ui.as_weak();
        u.on_dismiss(move || {
            CLOSED.set(now());
            if let Some(ui) = weak.upgrade() {
                draw(&ui);
            }
        });
        Updates { tx, active, ui: ui.as_weak() }
    }

    /// Is the page shown? Drawn again on every call: the language may have changed.
    pub fn set_page(&self, shown: bool) {
        if !self.active.swap(shown, Ordering::Relaxed) && shown {
            let _ = self.tx.send(Do::Look);
        }
        if let Some(ui) = self.ui.upgrade().filter(|_| shown) {
            draw(&ui);
        }
    }

    pub fn go_back(&self, with_settings: bool) {
        let _ = self.tx.send(Do::Run(if with_settings { vec!["rollback", "--with-settings"] } else { vec!["rollback"] }));
    }
}

/// An error of kvarts-update in words: (what happened and what to do, what stands under "Details")
fn problem(e: &Json) -> (String, String) {
    let text = e["text"].as_str().unwrap_or_default().to_string();
    let said = match e["code"].as_str().unwrap_or_default() {
        "network" => tr("GitHub cannot be reached. Check the connection and try again."),
        "checksum" | "damaged" => tr("The download is damaged, so nothing was installed. Try again."),
        "signature" => tr("The release is not signed by the makers of Kvarts, so it was not installed."),
        "format" => tr("The release cannot be read, so nothing was installed. Try again later."),
        "space" => tr("There is not enough free space for the update. Free some and try again."),
        "disk" => tr("The files could not be written. Check the free space and try again."),
        "locked" => tr("Another program is installing packages now. Try again when it is done."),
        "packages" => tr("The packages could not be installed. Update the whole system first, then try again."),
        "system" => tr("This version needs a newer system. Update the whole system first, then try again."),
        "refused" => tr("The password was not given, so nothing was changed."),
        "offline" => tr("The lists of updates could not be read. Check the connection and try again."),
        "upgrade" => tr("The system could not be updated. In a terminal, sudo pacman -Syu shows why."),
        "apps" => tr("The Flatpak apps could not be updated. See the details."),
        "unhealthy" => tr("Kvarts did not run steadily after the update."),
        "install" => tr("The installation failed."),
        "none" => tr("There is nothing to install."),
        "busy" => tr("An update is running already."),
        _ => tr("The update stopped. See the details."),
    };
    (said, text)
}

fn ago(t: u64) -> String {
    let s = now().saturating_sub(t);
    match s {
        0..60 => tr("just now"),
        60..3600 => fill(&tr("{m} min ago"), &[("m", &(s / 60))]),
        3600..86400 => fill(&tr("{h} h ago"), &[("h", &(s / 3600))]),
        _ => trn("{n} day ago", "{n} days ago", s / 86400).replace("{n}", &(s / 86400).to_string()),
    }
}

/// The headings are the same in the changelogs of all languages.
fn heading(text: &str) -> String {
    match text {
        "New" => trc("changelog", "New"),
        "Changed" => trc("changelog", "Changed"),
        "Fixed" => trc("changelog", "Fixed"),
        _ => text.into(),
    }
}

/// The notes are the changelog of the version: headings, points and paragraphs.
fn notes(text: &str) -> Vec<NoteLine> {
    let mut lines: Vec<NoteLine> = vec![];
    let mut open = false;
    for l in text.lines() {
        let t = l.trim().replace("**", "").replace('`', "");
        if let Some(h) = t.strip_prefix('#') {
            lines.push(NoteLine { text: ss(heading(h.trim_start_matches('#').trim())), head: true, point: false });
            open = false;
        } else if let Some(p) = t.strip_prefix("- ") {
            lines.push(NoteLine { text: ss(p), head: false, point: true });
            open = true;
        } else if t.is_empty() {
            open = false;
        } else if let Some(last) = lines.last_mut().filter(|_| open) {
            // a paragraph broken over lines in the file
            last.text = ss(format!("{} {t}", last.text));
        } else {
            lines.push(NoteLine { text: ss(t), head: false, point: false });
            open = true;
        }
    }
    lines
}

fn names(list: &Json) -> String {
    list.as_array().into_iter().flatten().filter_map(Json::as_str).collect::<Vec<_>>().join(", ")
}

/// The first names of a long list, and how many more there are.
fn shortened(list: &Json) -> String {
    const SHOWN: usize = 12;
    let all: Vec<&str> = list.as_array().into_iter().flatten().filter_map(Json::as_str).collect();
    let first = all[..all.len().min(SHOWN)].join(", ");
    if all.len() > SHOWN { fill(&tr("{list} and {n} more"), &[("list", &first), ("n", &(all.len() - SHOWN))]) } else { first }
}

/// The packages of the system and the Flatpak apps: (what can be done, which they are, is there something to update)
fn system(s: &Json, phase: &str, checking: bool, done: bool) -> (String, String, bool) {
    let working = match phase {
        "system" => Some(tr("Updating the system")),
        "apps" => Some(tr("Updating Flatpak apps")),
        _ => None,
    };
    if let Some(state) = working {
        return (state, tr("This can take a while. Do not turn the computer off"), false);
    }
    let len = |k: &str| s[k].as_array().map_or(0, Vec::len);
    let found = len("repo") + len("flatpak");
    let mut hint: Vec<String> = [("repo", tr("Packages: {list}")), ("flatpak", tr("Flatpak apps: {list}")), ("aur", tr("From the AUR, not updated from here: {list}"))]
        .into_iter()
        .filter(|(k, _)| len(k) > 0)
        .map(|(k, text)| fill(&text, &[("list", &shortened(&s[k]))]))
        .collect();
    let checked = s["checked"].as_u64().unwrap_or(0);
    let state = if checking {
        tr("Looking for updates…")
    } else if found > 0 {
        trn("{n} update is available", "{n} updates are available", found as u64).replace("{n}", &found.to_string())
    } else if checked == 0 {
        tr("Not looked for updates yet")
    } else if !s["error"].is_null() {
        tr("It is not known whether there are updates")
    } else {
        hint.insert(0, fill(&tr("Last look: {when}"), &[("when", &ago(checked))]));
        if done { tr("The system and the apps are updated") } else { tr("The system and the apps are up to date") }
    };
    // without pacman and Flatpak there is nothing this row could be about
    (state, hint.join("\n"), found > 0 && !checking)
}

fn draw(ui: &MainWindow) {
    SEEN.with_borrow(|seen| show(&ui.global::<UpdUi>(), seen));
}

fn show(u: &UpdUi, seen: &Seen) {
    u.set_t_check(ss(tr("Check now")));
    u.set_t_update(ss(tr("Update")));
    u.set_t_cancel(ss(tr("Cancel")));
    u.set_t_install(ss(trc("button", "Install")));
    u.set_t_log_out(ss(tr("Log out…")));
    u.set_t_go_back(ss(tr("Go back…")));
    u.set_t_login(ss(tr("Log out and in again to finish")));
    u.set_t_login_hint(ss(tr("The window manager still runs its old parts. Everything else is new already")));
    u.set_t_missing(ss(tr("Packages are missing")));
    u.set_t_back_hint(ss(tr("The version before is still on this computer")));
    u.set_t_system(ss(tr("System and apps")));
    u.set_t_update_all(ss(tr("Update all")));
    u.set_t_reboot(ss(tr("Restart to finish")));
    u.set_t_reboot_hint(ss(tr("The new kernel or graphics driver is used only after that")));
    u.set_t_restart(ss(tr("Restart…")));
    let null = Json::Null;
    let s = seen.status.as_ref().unwrap_or(&null);
    let str = |v: &Json| v.as_str().unwrap_or_default().to_string();
    let to = |text: String, version: &str| fill(&text, &[("version", &version)]);

    let is = &s["installed"];
    let version = str(&is["version"]);
    let how = str(&is["how"]);
    u.set_version(ss(if version.is_empty() { String::new() } else { format!("Kvarts {version}") }));
    let commit: String = str(&is["commit"]).chars().take(7).collect();
    let source = fill(&tr("Built from the sources, {commit}"), &[("commit", &commit)]);
    u.set_origin(ss(match how.as_str() {
        "source" => source.trim_end_matches([',', ' ']).to_string(),
        "pacman" => tr("Installed by pacman"),
        _ => str(&is["date"]),
    }));

    let found = str(&s["found"]["version"]);
    let run = &s["run"];
    let phase = str(&run["phase"]);
    let busy = !phase.is_empty();
    // the system is being updated: the row about Kvarts stays as it was
    let elsewhere = matches!(phase.as_str(), "system" | "apps");
    let blocked = !s["blocked"].is_null();
    let checked = s["checked"].as_u64().unwrap_or(0);
    let outcome = &s["outcome"];
    let ended = outcome["time"].as_u64().unwrap_or(0);
    let closed = CLOSED.get();
    // how the last work ended is news until the next look
    let news = ended >= checked && ended > closed && !busy && !seen.checking;
    let done = news && outcome["error"].is_null() && ended > 0;

    let (mut title, mut hint) = if seen.status.is_none() {
        (tr("Reading…"), String::new())
    } else if busy && !elsewhere {
        let target = str(&run["to"]);
        match phase.as_str() {
            "download" => (to(tr("Downloading Kvarts {version}"), &target), tr("You can go on working")),
            "packages" => (tr("Installing packages"), tr("Asks for your password")),
            "install" => (to(tr("Installing Kvarts {version}"), &target), tr("This takes some minutes. The panel disappears for a moment at the end, your windows stay")),
            "watch" => (tr("Checking that everything runs"), tr("If it does not, the version before comes back by itself")),
            _ => (to(tr("Going back to Kvarts {version}"), &str(&run["from"])), tr("This takes some minutes. Your windows stay")),
        }
    } else if seen.checking {
        (tr("Looking for a new version…"), String::new())
    } else if !s["broken"].is_null() {
        (tr("The last update broke off"), tr("Update again to finish it, or go back to the version before"))
    } else if !found.is_empty() {
        let mb = (s["found"]["size"].as_u64().unwrap_or(0) >> 20).max(1);
        let size = if s["ready"] == true { tr("Downloaded") } else { fill(&tr("{n} MB to download"), &[("n", &mb)]) };
        let after = match s["effect"].as_str() {
            Some("live") => tr("works at once, no new login"),
            Some("programs") => tr("open programs take it when you start them again"),
            Some("login") => tr("needs a new login at the end"),
            _ => tr("if a new login is needed, you will be told here"),
        };
        (to(tr("Kvarts {version} is available"), &found), format!("{size} · {after}"))
    } else if checked == 0 {
        (tr("Not looked for updates yet"), String::new())
    } else {
        (tr("No newer version"), fill(&tr("Last look: {when}"), &[("when", &ago(checked))]))
    };
    let (sys_state, sys_hint, sys_can) = system(&s["system"], &phase, seen.checking, done && outcome["what"] == "system");
    u.set_sys_state(ss(if seen.status.is_none() { String::new() } else { sys_state }));
    u.set_sys_hint(ss(sys_hint));
    u.set_sys_can_update(sys_can && !busy);
    u.set_reboot(s["reboot"] == true);
    if done && outcome["what"] != "system" {
        match outcome["what"].as_str() {
            Some("packages") => title = tr("The packages are installed"),
            Some("rollback") => (title, hint) = (to(tr("Kvarts {version} is back"), &str(&outcome["to"])), tr("Open this window again to see its Settings")),
            _ => (title, hint) = (to(tr("Kvarts {version} is installed"), &str(&outcome["to"])), tr("Open this window again to see its Settings")),
        }
        if outcome["effect"] == "programs" {
            hint = tr("Programs that are open take the changes when you start them again");
        }
    }
    if blocked && !found.is_empty() && !busy && !seen.checking {
        hint = match how.as_str() {
            "pacman" => tr("It comes with the updates of the system"),
            _ => tr("The last installation did not finish. Run install.sh again"),
        };
    }
    u.set_state(ss(title));
    u.set_hint(ss(hint));
    u.set_busy(busy || seen.checking || seen.status.is_none());
    u.set_progress(if phase == "download" { run["percent"].as_f64().unwrap_or(0.0) as f32 / 100.0 } else { -1.0 });
    u.set_can_cancel(phase == "download");
    u.set_can_update(!blocked && !busy && !seen.checking && (!found.is_empty() || !s["broken"].is_null()));

    let adds = names(&s["adds"]);
    let mut also = Vec::new();
    if how == "source" && !found.is_empty() && !busy && !seen.checking {
        also.push(tr("Replaces your build from the sources with the finished one. The folder with the sources is not changed"));
    }
    if !adds.is_empty() && !busy {
        also.push(fill(&tr("Also installs packages: {list}"), &[("list", &adds)]));
    }
    u.set_also(ss(also.join("\n")));
    u.set_missing(ss(names(&s["missing"])));
    u.set_login(s["login"] == true);
    let back = str(&s["rollback"]);
    u.set_back_title(ss(if back.is_empty() || busy || blocked { String::new() } else { to(tr("Go back to Kvarts {version}"), &back) }));
    u.set_back(ss(back));

    // the work first, then the look; closing it, a cancel and a running job take it away
    let quiet = |e: &Json| e.is_null() || e["code"] == "canceled";
    let (mut said, mut more) = if news && !quiet(&outcome["error"]) {
        problem(&outcome["error"])
    } else if checked > closed && !busy && !seen.checking && !quiet(&s["error"]) {
        problem(&s["error"])
    } else if s["system"]["checked"].as_u64().unwrap_or(0) > closed && !busy && !seen.checking && !quiet(&s["system"]["error"]) {
        problem(&s["system"]["error"])
    } else {
        Default::default()
    };
    if news && outcome["restored"] == true {
        said = format!("{said} {}", to(tr("Kvarts {version} is in place again."), &str(&outcome["from"])));
    }
    if !said.is_empty() && news && outcome["what"] != "packages" {
        more = format!("{more}\njournalctl --user -u kvarts-update-work").trim().to_string();
    }
    u.set_problem(ss(said));
    u.set_details(ss(more));

    let texts = &s["found"]["notes"];
    let own = str(&texts[current().lang.split(['_', '-', '.']).next().unwrap_or("en")]);
    let text = if own.is_empty() { str(&texts["en"]) } else { own };
    let lines = if busy { vec![] } else { notes(&text) };
    u.set_t_notes(ss(if lines.is_empty() { String::new() } else { to(tr("What is new in {version}"), &found) }));
    u.set_notes(ModelRc::from(Rc::new(VecModel::from(lines))));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_are_taken_apart() {
        let n = notes("### Added\n\n- One `thing`\n  that goes on\n- **Two**\n\nA word.\n");
        let n: Vec<_> = n.iter().map(|l| (l.text.as_str(), l.head, l.point)).collect();
        assert_eq!(n, [("Added", true, false), ("One thing that goes on", false, true), ("Two", false, true), ("A word.", false, false)]);
    }

    #[test]
    fn every_error_has_words() {
        for code in ["network", "checksum", "damaged", "signature", "format", "space", "disk", "locked", "packages", "system", "refused", "unhealthy", "install", "none", "busy", "offline", "upgrade", "apps"] {
            assert_ne!(problem(&serde_json::json!({ "code": code, "text": "" })).0, problem(&Json::Null).0, "{code}");
        }
    }
}
