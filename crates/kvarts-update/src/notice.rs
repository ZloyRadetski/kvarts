//! Notifications: a new version, missing packages. Each is shown once; the button opens the page in Settings.

use crate::{Fail, Updater, packages};
use kvarts_config::i18n::{self, fill, tr};
use std::process::{Command, Stdio};

impl Updater {
    /// Shows what was not told yet. `versions`: does this install look for new ones?
    pub fn tell(&mut self, versions: bool) -> Result<(), Fail> {
        if let Some(v) = self.found().filter(|_| versions).map(|d| d.version.clone()).filter(|v| *v != self.state.told.version) {
            if start("version") {
                self.state.told.version = v;
            }
        }
        // told again when others are missing, and when they come to be missing anew
        let missing = packages::missing();
        if missing != self.state.told.packages && (missing.is_empty() || start("packages")) {
            self.state.told.packages = missing;
        }
        self.save()
    }
}

/// A unit of its own: it waits for the button as long as the notification is there.
fn start(what: &str) -> bool {
    let unit = format!("kvarts-update-notice-{what}");
    let me = std::env::current_exe().unwrap_or_else(|_| "kvarts-update".into());
    // the one before, still waiting, is about something older
    let _ = Command::new("systemctl").args(["--user", "stop", &unit]).stderr(Stdio::null()).status();
    let run = Command::new("systemd-run").args(["--user", "--quiet", "--collect", "--unit", &unit, "--"]).arg(me).args(["notice", what]).status();
    run.is_ok_and(|s| s.success())
}

/// Shows it and waits.
pub fn show(what: &str) -> Result<(), Fail> {
    let store = kvarts_config::Store::load();
    i18n::set_lang(&i18n::ui_lang(store.get("locale.lang").as_ref().and_then(|v| v.as_str())));
    let (icon, title, text) = if what == "version" {
        let Some(version) = Updater::view().found().map(|d| d.version.clone()) else { return Ok(()) };
        let title = fill(&tr("Kvarts {version} is available"), &[("version", &version)]);
        ("software-update-available", title, tr("See what is new, and install it when it suits you."))
    } else {
        let missing = packages::missing();
        if missing.is_empty() {
            return Ok(());
        }
        let text = fill(&tr("Some functions do not work without them: {list}."), &[("list", &missing.join(", "))]);
        ("dialog-warning", tr("Packages for Kvarts are missing"), text)
    };
    let open = format!("open={}", tr("Open"));
    let out = Command::new("notify-send").args(["-a", "Kvarts", "-i", icon, "-A", &open, "--", &title, &text]).output()?;
    if String::from_utf8_lossy(&out.stdout).trim() == "open" {
        let settings = std::env::current_exe()?.with_file_name("kvarts-settings");
        // not a part of this unit, which ends now
        Command::new("systemd-run").args(["--user", "--quiet", "--collect", "--"]).arg(settings).arg("updates").status()?;
    }
    Ok(())
}
