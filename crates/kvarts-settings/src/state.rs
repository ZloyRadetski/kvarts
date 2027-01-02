//! Fields with `state = "…"`: what the system keeps (time zone, network time, default applications, autostart).
//! Their value is read from the system (kept here until the page is left or a change comes back) and a change is
//! made at once, off the window's thread since it may wait for a password. Nothing of it goes into a profile.
use crate::{ss, App, BindItem, Row};
use kvarts_config::i18n::tr;
use kvarts_config::{desktop, state, Field};
use serde_json::{json, Value as Json};
use slint::{ModelRc, VecModel};
use std::rc::Rc;

/// Local date and time in the language of LC_TIME: ("14:05:33", "Monday, 21 December 2026", "+03:00")
pub fn now(seconds: bool, h24: bool) -> (String, String, String) {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| unsafe {
        libc::setlocale(libc::LC_TIME, c"".as_ptr());
    });
    let fmt = |f: &std::ffi::CStr| -> String {
        unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&t, &mut tm);
            let mut buf = [0u8; 128];
            let n = libc::strftime(buf.as_mut_ptr().cast(), buf.len(), f.as_ptr(), &tm);
            String::from_utf8_lossy(&buf[..n]).into_owned()
        }
    };
    let time = match (h24, seconds) {
        (true, true) => fmt(c"%H:%M:%S"),
        (true, false) => fmt(c"%H:%M"),
        (false, true) => fmt(c"%I:%M:%S %p"),
        (false, false) => fmt(c"%I:%M %p"),
    };
    let z = fmt(c"%z");
    let offset = if z.len() == 5 { format!("{}:{}", &z[..3], &z[3..]) } else { z };
    (time, fmt(c"%A, %e %B %Y").replace("  ", " "), offset)
}

impl App {
    pub(crate) fn state_value(&self, s: &str) -> Option<Json> {
        if let Some(v) = self.states.borrow().get(s) {
            return Some(v.clone());
        }
        let v = state::get(s, &self.lang.borrow())?;
        self.states.borrow_mut().insert(s.to_string(), v.clone());
        Some(v)
    }

    /// read the system again on the next look
    pub(crate) fn state_forget(&self) {
        self.states.borrow_mut().clear();
    }

    /// Change it: shown at once, made in the background; a failure puts the system's value back and says why.
    pub(crate) fn state_set(&self, f: &Field, v: Json) {
        let Some(s) = f.state.clone() else { return };
        if !matches!(s.as_str(), "time.set" | "about.host") {
            if self.states.borrow().get(&s) == Some(&v) {
                return;
            }
            self.states.borrow_mut().insert(s.clone(), v.clone());
        }
        // switching the audio device or profile changes the active volume/mute/balance/ports too
        let refresh_sound = matches!(s.as_str(), "sound.sink" | "sound.source" | "sound.profile");
        if refresh_sound {
            self.states.borrow_mut().retain(|k, _| !k.starts_with("sound.") || k == &s);
        }
        if self.reg().is_condition(&f.key) || refresh_sound { self.rebuild() } else { self.update_row(&f.key) }
        let tx = self.done.clone();
        let title = f.title.get(&self.lang.borrow()).to_string();
        std::thread::spawn(move || {
            let msg = match state::set(&s, &v) {
                Ok(()) => String::new(),
                Err(e) if e.is_empty() => format!("{title}: {}", tr("not changed")),
                Err(e) => format!("{title}: {e}"),
            };
            let _ = tx.send(msg);
        });
    }

    /// the row of a `state` field; false = not one, build it the usual way
    pub(crate) fn state_row(&self, f: &Field, row: &mut Row) -> bool {
        let Some(s) = f.state.as_deref() else { return false };
        row.overridden = false;
        row.changed = false;
        match s {
            "time.now" => {
                let h24 = self.lookup("general.clock24").and_then(|v| v.as_bool()).unwrap_or(true);
                let (time, date, offset) = now(true, h24);
                let zone = self.state_value("time.zone").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                row.kind = ss("clock");
                row.display = ss(time);
                row.desc = ss(format!("{date} · {} {offset}", zone.replace('_', " ")).trim_end().to_string());
            }
            "time.synced" => {
                row.kind = ss("info");
                let yes = self.state_value(s).and_then(|v| v.as_bool()).unwrap_or(false);
                row.display = ss(if yes { tr("Yes") } else { tr("Not yet") });
            }
            "time.zone" => {
                row.kind = ss("pick");
                row.display = ss(self.state_value(s).and_then(|v| v.as_str().map(|z| z.replace('_', " "))).unwrap_or_else(|| tr("unknown")));
                row.button = ss(tr("Change…"));
            }
            "time.set" => {
                row.kind = ss("text");
                row.text = ss(self.transient.borrow().get(&f.key).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default());
                row.label = ss("2026-12-21 14:05");
                row.button = ss(f.button.as_ref().map(|b| b.get(&self.lang.borrow())).unwrap_or_else(|| tr("Set")));
            }
            "about.host" => {
                row.kind = ss("text");
                let cur = self.transient.borrow().get(&f.key).and_then(|v| v.as_str().map(str::to_owned))
                    .or_else(|| self.state_value(s).and_then(|v| v.as_str().map(str::to_owned)))
                    .unwrap_or_default();
                row.text = ss(cur);
                row.label = ss("my-computer");
                row.button = ss(f.button.as_ref().map(|b| b.get(&self.lang.borrow())).unwrap_or_else(|| tr("Rename")));
            }
            "autostart" => {
                row.kind = ss("apps");
                let items: Vec<BindItem> = desktop::autostart(&self.lang.borrow())
                    .into_iter()
                    .map(|a| BindItem { t: ss(&a.id), tl: ss(&a.name), al: ss(&a.command), a: ss(if a.enabled { "on" } else { "" }), del: !a.system })
                    .collect();
                row.items = ModelRc::from(Rc::new(VecModel::from(items)));
                row.text = ss(tr("Nothing starts at login."));
                row.button = ss(tr("Add program…"));
                row.label = ss(tr("Add command"));
                row.display = ss(tr("A command, as typed in a terminal"));
            }
            _ if f.kind == kvarts_config::Kind::Choice => {
                let cur = self.state_value(s).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                let mut choices: Vec<crate::Choice> = state::choices(s, &self.lang.borrow())
                    .into_iter()
                    .map(|(v, l)| crate::Choice { value: ss(v), label: ss(l), ..Default::default() })
                    .collect();
                if !cur.is_empty() && !choices.iter().any(|c| c.value == cur.as_str()) {
                    // set elsewhere to a program that does not say it opens this
                    let name = if s.starts_with("default:") || s == "terminal" {
                        desktop::entry(&cur, &self.lang.borrow()).map(|e| e.name).unwrap_or_else(|| cur.clone())
                    } else {
                        cur.clone()
                    };
                    choices.insert(0, crate::Choice { value: ss(&cur), label: ss(name), ..Default::default() });
                }
                if cur.is_empty() {
                    choices.insert(0, crate::Choice { value: ss(""), label: ss(tr("— not chosen —")), ..Default::default() });
                }
                if choices.is_empty() {
                    choices.push(crate::Choice { value: ss(""), label: ss(tr("— nothing found —")), ..Default::default() });
                }
                row.kind = ss("choice");
                row.label = choices.iter().find(|c| c.value == cur.as_str()).map(|c| c.label.clone()).unwrap_or_default();
                row.choices = ModelRc::from(Rc::new(VecModel::from(choices)));
                row.text = ss(cur);
            }
            _ => return false,
        }
        true
    }

    /// the button of a `state` row; false = not one
    pub(crate) fn state_action(&self, f: &Field) -> bool {
        match f.state.as_deref() {
            Some("time.zone") => self.pick_system(&f.key, kvarts_proto::PickKind::Zone),
            Some("time.set") => {
                let typed = self.transient.borrow().get(&f.key).cloned().unwrap_or(json!(""));
                if state::parse_time(typed.as_str().unwrap_or("")).is_none() {
                    self.field_error(&f.key, tr("Type the date and time as 2026-12-21 14:05"));
                } else {
                    self.state_set(f, typed);
                }
            }
            Some("about.host") => {
                let typed = self.transient.borrow().get(&f.key).cloned().unwrap_or(json!(""));
                let name = typed.as_str().unwrap_or("").trim();
                if !state::valid_hostname(name) {
                    self.field_error(&f.key, tr("Use only letters, digits and hyphens (no spaces)"));
                } else {
                    self.state_set(f, json!(name));
                }
            }
            _ => return false,
        }
        true
    }

    /// the edits of the autostart list: `on:ID`, `off:ID`, `del:ID`, `cmd:COMMAND`, `app` (asks the shell)
    pub(crate) fn autostart_op(&self, f: &Field, op: &str) {
        let (what, arg) = op.split_once(':').unwrap_or((op, ""));
        let res = match what {
            "on" | "off" => desktop::autostart_enable(arg, what == "on"),
            "del" => desktop::autostart_remove(arg),
            "cmd" if !arg.trim().is_empty() => desktop::autostart_add_command(arg).map(|_| ()),
            "app" => {
                self.pick_system(&f.key, kvarts_proto::PickKind::App);
                return;
            }
            _ => return,
        };
        self.autostart_changed(res);
        self.update_row(&f.key);
    }

    pub(crate) fn autostart_add(&self, key: &str, app: &str) {
        self.autostart_changed(desktop::autostart_add_app(app).map(|_| ()));
        self.update_row(key);
    }

    fn autostart_changed(&self, res: std::io::Result<()>) {
        match res {
            // the session starts the entries through systemd's generator: let it see the change
            Ok(()) => kvarts_config::apply::run_cmd("systemctl --user daemon-reload"),
            Err(e) => self.say(format!("{}: {e}", tr("Autostart"))),
        }
    }

    /// once a second on the Date & time page: the clock row
    pub(crate) fn state_tick(&self) {
        if self.index.borrow().contains_key("time.now") {
            self.update_row("time.now");
        }
    }
}
