//! A colour swatch and a font field open the system picker: a window of the shell, asked through kvarts-shelld
//! (shell.sock). While the user chooses a colour it is staged like any edit (so the desktop shows it, preview.rs);
//! cancelling puts back what was there. Without a shell there is no picker: the field beside still works.
use crate::{color, App, MainWindow, Picker as Ui};
use kvarts_config::{i18n::tr, schema::Kind};
use kvarts_proto::{PickKind, PickState, ShellCommand, ShellEvent};
use serde_json::{json, Value as Json};
use slint::{ComponentHandle, Weak};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    rc::Rc,
};

struct Asked {
    key: String,
    /// the setting before the picker opened
    before: Json,
    kind: PickKind,
    /// the value the picker opened with (an inherited one is not stored: choosing it again means `before`)
    shown: String,
}

#[derive(Default)]
pub struct Pick {
    /// open while the app runs: closing it cancels the request
    sock: RefCell<Option<UnixStream>>,
    asked: RefCell<HashMap<String, Asked>>,
    serial: Cell<u32>,
}

fn socket() -> PathBuf {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    var("KVARTS_RUNTIME_DIR").unwrap_or_else(|| var("XDG_RUNTIME_DIR").unwrap_or_default().join("kvarts")).join("shell.sock")
}

/// connect and pass every answer to the window's thread
fn connect(ui: Weak<MainWindow>) -> std::io::Result<UnixStream> {
    let sock = UnixStream::connect(socket())?;
    let lines = BufReader::new(sock.try_clone()?).lines();
    std::thread::spawn(move || {
        let tell = |tag: String, color: String, state: &'static str| {
            let _ = ui.upgrade_in_event_loop(move |ui| ui.global::<Ui>().invoke_answered(tag.into(), color.into(), state.into()));
        };
        for line in lines.map_while(Result::ok) {
            if let Ok(ShellEvent::Picked { tag, value, state }) = serde_json::from_str(&line) {
                let state = match state {
                    PickState::Live => "live",
                    PickState::Accept => "accept",
                    PickState::Cancel => "cancel",
                    PickState::Unavailable => "unavailable",
                };
                tell(tag, value, state);
            }
        }
        tell(String::new(), String::new(), "lost");
    });
    Ok(sock)
}

impl App {
    fn pick_send(&self, c: &ShellCommand) -> bool {
        let mut sock = self.pick.sock.borrow_mut();
        let line = serde_json::to_string(c).unwrap_or_default();
        // a shell that was restarted: the old connection is dead, make one more
        for _ in 0..2 {
            if sock.is_none() {
                *sock = self.ui.upgrade().and_then(|ui| connect(ui.as_weak()).ok());
            }
            match sock.as_mut().map(|s| writeln!(s, "{line}")) {
                Some(Ok(())) => return true,
                _ => *sock = None,
            }
        }
        false
    }

    fn no_picker(&self, kind: PickKind) {
        self.say(match kind {
            PickKind::Color => tr("The desktop shell is not running: type the colour as #rrggbb"),
            PickKind::Font => tr("The desktop shell is not running: type the font's family name"),
            PickKind::App | PickKind::Zone => tr("The desktop shell is not running: it shows the list to choose from"),
            PickKind::Icon => return,
        });
    }

    pub(crate) fn pick_show(&self, key: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let kind = if f.kind == Kind::Font { PickKind::Font } else { PickKind::Color };
        let shown = match kind {
            // a colour: no setting here is an application, an icon or a time zone
            PickKind::Color | PickKind::App | PickKind::Icon | PickKind::Zone => self.shown_color(f),
            // nothing of one's own (or an emptied field): the theme's family
            PickKind::Font => {
                let own = self.value(f).as_str().unwrap_or("").to_string();
                if own.is_empty() { self.default_for(f).as_str().unwrap_or("").to_string() } else { own }
            }
        };
        let before = self.lookup(key).unwrap_or_else(|| self.committed(f));
        self.pick.serial.set(self.pick.serial.get() + 1);
        let tag = format!("{key}#{}", self.pick.serial.get());
        let title = f.title.get(&self.lang.borrow()).to_string();
        self.pick.asked.borrow_mut().insert(tag.clone(), Asked { key: key.into(), before, kind, shown: shown.clone() });
        if !self.pick_send(&ShellCommand::Pick { tag: tag.clone(), kind, value: shown, alpha: false, palette: vec![], title }) {
            self.pick.asked.borrow_mut().remove(&tag);
            self.no_picker(kind);
        }
    }

    /// a window of the shell to choose a time zone or an application for a field the system keeps (state.rs):
    /// only what is accepted counts, nothing is previewed
    pub(crate) fn pick_system(&self, key: &str, kind: PickKind) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let shown = match kind {
            PickKind::Zone => self.lookup(key).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
            _ => String::new(),
        };
        self.pick.serial.set(self.pick.serial.get() + 1);
        let tag = format!("{key}#{}", self.pick.serial.get());
        let title = f.title.get(&self.lang.borrow()).to_string();
        self.pick.asked.borrow_mut().insert(tag.clone(), Asked { key: key.into(), before: Json::Null, kind, shown: shown.clone() });
        if !self.pick_send(&ShellCommand::Pick { tag: tag.clone(), kind, value: shown, alpha: false, palette: vec![], title }) {
            self.pick.asked.borrow_mut().remove(&tag);
            self.no_picker(kind);
        }
    }

    fn pick_answered(&self, tag: &str, value: &str, state: &str) {
        if state == "lost" {
            // the shell went away: what was chosen stays as a pending change
            self.pick.sock.borrow_mut().take();
            self.pick.asked.borrow_mut().clear();
            return;
        }
        let asked = {
            let mut all = self.pick.asked.borrow_mut();
            match state {
                "live" => all.get(tag).map(|a| (a.key.clone(), a.before.clone(), a.kind, a.shown.clone())),
                _ => all.remove(tag).map(|a| (a.key, a.before, a.kind, a.shown)),
            }
        };
        let Some((key, before, kind, shown)) = asked else { return };
        if matches!(kind, PickKind::Zone | PickKind::App) {
            let reg = self.reg();
            match (state, reg.field(&key)) {
                ("accept", Some(f)) if !value.is_empty() && f.kind == Kind::Apps => self.autostart_add(&key, value),
                ("accept", Some(f)) if !value.is_empty() && value != shown => self.state_set(f, json!(value)),
                ("live" | "accept" | "cancel", _) => {}
                _ => self.no_picker(kind),
            }
            return;
        }
        match state {
            "live" | "accept" => {
                let chosen = match kind {
                    PickKind::Color => match color::parse(value) {
                        Some(c) => color::hex(c),
                        None => return,
                    },
                    PickKind::Font if value.is_empty() => return,
                    PickKind::Font => value.to_string(),
                    PickKind::App | PickKind::Icon | PickKind::Zone => return,
                };
                self.set_value(&key, if chosen.eq_ignore_ascii_case(&shown) { before } else { json!(chosen) });
            }
            "cancel" => self.set_value(&key, before),
            _ => self.no_picker(kind),
        }
    }

    /// forget what was asked and close the window
    pub(crate) fn pick_drop(&self) {
        let tags: Vec<String> = self.pick.asked.borrow_mut().drain().map(|(tag, _)| tag).collect();
        for tag in tags {
            self.pick_send(&ShellCommand::PickCancel { tag });
        }
    }
}

pub(crate) fn wire(app: &Rc<App>, ui: &MainWindow) {
    let p = ui.global::<Ui>();
    let a = app.clone();
    p.on_show(move |key| a.pick_show(&key));
    let a = app.clone();
    p.on_answered(move |tag, color, state| a.pick_answered(&tag, &color, &state));
}
