//! The Shortcuts page: rows of keys and commands, and recording a key press. Values are only stored here;
//! `kvarts-wmd` applies them to KWin.

use crate::{App, BindItem, Row, ss};
use kvarts_config::{Field, Kind, i18n::tr, schema::Registry};
use kvarts_keys::{Action, OWN, accel::Accel};
use kvarts_proto::{Command, Event};
use serde_json::{Value as Json, json};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use winit::event::WindowEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey, NativeKey};

/// the pseudo component of the two drags, which only a mouse button can do
const DRAG: &str = "mouse";

/// The Shortcuts page shows every key the system has bound: what no manifest lists gets a row here, in a
/// section per component. `stored` keeps the rows of chosen actions even when nothing is bound to them.
pub(crate) fn add_system_sections(reg: &mut Registry, stored: &dyn Fn(&str) -> bool) {
    let Ok(mut all) = Accel::new().and_then(|b| b.all()) else { return };
    let listed: Vec<Action> = reg.fields().filter_map(|f| f.shortcut.as_deref().and_then(Action::from_id)).collect();
    all.retain(|l| {
        let a = &l.action;
        // "Pointer X" is how the Super keys of X are bound (kwin/mouse)
        a.component != OWN
            && !listed.contains(a)
            && !(a.component == "kwin" && a.name.starts_with("Pointer "))
            && (!l.keys.is_empty() || stored(&kvarts_keys::system_key(a)))
    });
    all.sort_by_cached_key(|l| (l.action.component != "kwin", l.component_title.to_lowercase(), l.title.to_lowercase()));
    let Some(page) = reg.pages.iter_mut().find(|p| p.page.id == "shortcuts") else { return };
    for group in all.chunk_by(|a, b| a.action.component == b.action.component) {
        let fields: Vec<Json> = group
            .iter()
            .map(|l| {
                json!({"key": kvarts_keys::system_key(&l.action), "kind": "shortcut", "title": l.title,
                    "shortcut": format!("{}/{}", l.action.component, l.action.name)})
            })
            .collect();
        let section = json!({"id": format!("sys-{}", group[0].action.component), "title": group[0].component_title, "field": fields});
        match serde_json::from_value(section) {
            Ok(s) => page.sections.push(s),
            Err(e) => eprintln!("kvarts-settings: shortcuts of the system: {e}"),
        }
    }
}

/// kvarts-wmd unbinds the mouse shortcuts while one is recorded, so that a click with Super reaches the window
fn mouse_pause(on: bool) {
    kvarts_ipc::blocking::call("wm", &Command::MousePause { on }, Duration::from_secs(1), |e: Event| match e {
        Event::MousePaused { on: now } if now == on => Some(()),
        _ => None,
    });
}

#[derive(Default)]
pub struct Keys {
    bus: RefCell<Option<Rc<Accel>>>,
    /// field and, for commands, the row that is being recorded
    recording: RefCell<Option<(String, Option<usize>)>>,
    /// Meta went down and nothing else since: releasing it binds Meta alone
    lone_meta: Cell<bool>,
    /// the most modifiers held at once while recording: Ctrl, Alt, Shift, Meta
    held: std::cell::Cell<[bool; 4]>,
    timeout: slint::Timer,
    /// what the last recording took away from whom, shown under the field
    note: RefCell<(String, String)>,
}

impl Keys {
    fn bus(&self) -> Option<Rc<Accel>> {
        if self.bus.borrow().is_none() {
            *self.bus.borrow_mut() = Accel::new().ok().map(Rc::new);
        }
        self.bus.borrow().clone()
    }
}

fn list(v: &Json) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// what a chip says: title bar clicks have words, keys and buttons are their own name
fn label(k: &str) -> String {
    match k {
        "TitleMMB" => tr("Title bar: middle button"),
        "TitleRMB" => tr("Title bar: right button"),
        "TitleWheel" => tr("Title bar: wheel"),
        _ => k.to_string(),
    }
}

fn extra_key(key: &Key) -> Option<i32> {
    let name = match key {
        Key::Named(n) => match n {
            NamedKey::MediaPlay | NamedKey::MediaPlayPause => "Media Play",
            NamedKey::MediaPause => "Media Pause",
            NamedKey::MediaStop => "Media Stop",
            NamedKey::MediaTrackPrevious => "Media Previous",
            NamedKey::MediaTrackNext => "Media Next",
            NamedKey::MediaRecord => "Media Record",
            NamedKey::AudioVolumeUp => "Volume Up",
            NamedKey::AudioVolumeDown => "Volume Down",
            NamedKey::AudioVolumeMute => "Volume Mute",
            NamedKey::BrightnessUp => "Monitor Brightness Up",
            NamedKey::BrightnessDown => "Monitor Brightness Down",
            NamedKey::BrowserBack => "Back",
            NamedKey::BrowserForward => "Forward",
            NamedKey::BrowserRefresh => "Refresh",
            NamedKey::BrowserHome => "Home Page",
            NamedKey::BrowserSearch => "Search",
            NamedKey::BrowserFavorites => "Favorites",
            NamedKey::LaunchMail => "Launch Mail",
            // MyComputer and Calculator
            NamedKey::LaunchApplication1 => "Explorer",
            NamedKey::LaunchApplication2 => "Calculator",
            NamedKey::LaunchMediaPlayer | NamedKey::LaunchMusicPlayer => "Launch Media",
            NamedKey::LaunchWebBrowser => "WWW",
            NamedKey::LaunchScreenSaver => "Screen Saver",
            NamedKey::Eject => "Eject",
            NamedKey::WakeUp => "Wake Up",
            NamedKey::Standby => "Sleep",
            NamedKey::Power => "Power Off",
            _ => return None,
        },
        Key::Unidentified(NativeKey::Xkb(sym)) => return kvarts_keys::xf86(*sym),
        _ => return None,
    };
    kvarts_keys::code(name)
}

fn model(items: Vec<BindItem>) -> ModelRc<BindItem> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

impl App {
    pub(crate) fn shortcut_row(&self, f: &Field, v: &Json, row: &mut Row) {
        row.kind = ss("shortcut");
        row.items = model(list(v).into_iter().map(|k| BindItem { tl: ss(&label(&k)), ..Default::default() }).collect());
        row.button = ss(tr("+ Key or button"));
        row.text = ss(tr("Not set"));
        self.note_row(f, row);
    }

    pub(crate) fn commands_row(&self, f: &Field, v: &Json, row: &mut Row) {
        row.kind = ss("commands");
        row.items = model(
            list(v).iter()
                .filter_map(|l| l.split_once('\t'))
                .map(|(k, c)| BindItem { tl: ss(if k.is_empty() { tr("Set keys") } else { k.to_string() }), a: ss(c), ..Default::default() })
                .collect(),
        );
        row.button = ss(tr("+ Add command"));
        row.text = ss(tr("Command"));
        self.note_row(f, row);
    }

    fn note_row(&self, f: &Field, row: &mut Row) {
        let note = self.keys.note.borrow();
        if note.0 == f.key {
            row.label = ss(&note.1);
        }
    }

    /// the keys of an action nobody has chosen keys for: as they are, or as they were before we borrowed it
    /// The mouse triggers of the field's default come on top (a drag has nothing else).
    pub(crate) fn present_keys(&self, f: &Field) -> Json {
        let Some(a) = f.shortcut.as_deref().and_then(Action::from_id) else { return json!([]) };
        let mouse = list(&Registry::default_of(f));
        if a.component == DRAG {
            return json!(mouse);
        }
        let current = || self.keys.bus().and_then(|b| b.keys(&a).ok());
        // a row built from the system shows what KWin has now; once chosen, its default is what it had before
        let system = f.key.starts_with(kvarts_keys::SYSTEM);
        let before = (!system || self.store.borrow().get(&f.key).is_some()).then(|| kvarts_keys::original(&a)).flatten();
        let codes = before.or_else(current).unwrap_or_default();
        json!(codes.into_iter().map(kvarts_keys::format).chain(mouse).collect::<Vec<_>>())
    }

    fn entries(&self, key: &str) -> Vec<String> {
        self.reg().field(key).map(|f| list(&self.value(f))).unwrap_or_default()
    }

    pub(crate) fn shortcut_op(self: &Rc<Self>, key: &str, op: &str) {
        let commands = self.reg().field(key).is_some_and(|f| f.kind == Kind::Commands);
        let mut entries = self.entries(key);
        let (verb, rest) = op.split_once(':').unwrap_or((op, ""));
        match verb {
            "add" if commands => entries.push("\t".into()),
            "add" => return self.record(key, None),
            "rec" => return self.record(key, rest.parse().ok()),
            "del" => match rest.parse::<usize>() {
                Ok(i) if i < entries.len() => { entries.remove(i); }
                _ => return,
            },
            "set" => {
                let Some((i, text)) = rest.split_once(':') else { return };
                let Some(e) = i.parse::<usize>().ok().and_then(|i| entries.get_mut(i)) else { return };
                let keys = e.split('\t').next().unwrap_or_default().to_string();
                *e = format!("{keys}\t{}", text.replace('\t', " "));
                // no row refresh while typing (keeps the caret)
                self.stage(key, json!(entries));
                return self.refresh_status();
            }
            _ => return,
        }
        self.keys.note.borrow_mut().0.clear();
        self.set_value(key, json!(entries));
    }

    fn record(self: &Rc<Self>, key: &str, row: Option<usize>) {
        let Some(ui) = self.ui.upgrade() else { return };
        // while blocked, KWin hands Meta combinations to this window instead of acting on them
        if let Some(Err(e)) = self.keys.bus().map(|b| b.block(true)) {
            eprintln!("kvarts-settings: cannot pause global shortcuts: {e:#}");
        }
        mouse_pause(true);
        *self.keys.recording.borrow_mut() = Some((key.to_string(), row));
        self.keys.lone_meta.set(false);
        self.keys.held.set(Default::default());
        ui.set_t_record(ss(tr("Press a key, a button or the wheel with Super or Alt, or without them for the title bar")));
        ui.set_t_record_hint(ss(tr("Esc or a plain click cancels")));
        ui.set_recording(true);
        let app = Rc::downgrade(self);
        self.keys.timeout.start(slint::TimerMode::SingleShot, Duration::from_secs(10), move || {
            if let Some(app) = app.upgrade() {
                app.record_end();
            }
        });
    }

    pub(crate) fn record_end(&self) {
        if self.keys.recording.borrow_mut().take().is_none() {
            return;
        }
        self.keys.timeout.stop();
        mouse_pause(false);
        if let Some(b) = self.keys.bus() {
            let _ = b.block(false);
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_recording(false);
        }
    }

    pub(crate) fn record_key(&self, text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool, released: bool) {
        let is_meta = matches!(text.chars().next(), Some('\u{17}' | '\u{18}'));
        // any other key: the modifiers were not pressed for their own sake
        if text.chars().next().is_some_and(|c| !('\u{10}'..='\u{18}').contains(&c)) {
            self.keys.held.set(Default::default());
        }
        let name = if released {
            (is_meta && self.keys.lone_meta.replace(false)).then(|| "Meta".to_string())
        } else {
            self.keys.lone_meta.set(is_meta && !ctrl && !alt && !shift);
            if text == "\u{1b}" && !(ctrl || alt || shift || meta) {
                return self.record_end();
            }
            kvarts_keys::pressed(text, ctrl, alt, shift, meta)
        };
        let Some(name) = name else { return };
        let Some((key, row)) = self.keys.recording.borrow().clone() else { return };
        self.record_end();
        self.assign(&key, row, &name);
    }

    /// Two modifiers pressed and let go with nothing else (Alt+Shift). The window's own state of the modifiers is
    /// read: what the toolkit calls the key depends on which of the two went down first.
    fn record_modifiers(&self, mods: ModifiersState) {
        let Some((key, row)) = self.keys.recording.borrow().clone() else { return };
        let now = [mods.control_key(), mods.alt_key(), mods.shift_key(), mods.super_key()];
        let count = |m: [bool; 4]| m.iter().filter(|on| **on).count();
        let held = self.keys.held.get();
        if count(now) > count(held) {
            self.keys.held.set(now);
        } else if count(now) == 0 {
            let [ctrl, alt, shift, meta] = held;
            if let Some(name) = kvarts_keys::modifiers(ctrl, alt, shift, meta) {
                self.record_end();
                self.assign(&key, row, &name);
            }
        }
    }

    /// Media and extra keys never reach the recording sheet (the toolkit has no name for them), so they are
    /// taken from the window's own events.
    pub(crate) fn watch_extra_keys(self: &Rc<Self>, window: &slint::Window) {
        let app = Rc::downgrade(self);
        let mut mods = ModifiersState::empty();
        window.on_winit_window_event(move |_, event| {
            match event {
                WindowEvent::ModifiersChanged(m) => {
                    mods = m.state();
                    if let Some(app) = app.upgrade() {
                        app.record_modifiers(mods);
                    }
                }
                WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                    if let (Some(app), Some(code)) = (app.upgrade(), extra_key(&event.logical_key)) {
                        let target = app.keys.recording.borrow().clone();
                        if let Some((key, row)) = target {
                            app.record_end();
                            let mut name = String::new();
                            for (on, m) in [(mods.super_key(), "Meta+"), (mods.control_key(), "Ctrl+"), (mods.alt_key(), "Alt+"), (mods.shift_key(), "Shift+")] {
                                if on {
                                    name.push_str(m);
                                }
                            }
                            name.push_str(&kvarts_keys::format(code));
                            app.assign(&key, row, &name);
                            return EventResult::PreventDefault;
                        }
                    }
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }

    /// a button or a wheel step on the recording sheet. Without any modifier the middle and right buttons and
    /// the wheel mean the title bar; the rest cancels.
    pub(crate) fn record_mouse(&self, button: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) {
        self.keys.lone_meta.set(false);
        let mods = [(meta, "Meta"), (ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")];
        let name = mods.iter().filter(|(on, _)| *on).map(|(_, n)| *n).chain([button]).collect::<Vec<_>>().join("+");
        let Some((key, row)) = self.keys.recording.borrow().clone() else { return };
        self.record_end();
        let name = match name.as_str() {
            "MMB" | "RMB" => format!("Title{name}"),
            "WheelUp" | "WheelDown" => "TitleWheel".to_string(),
            _ => name,
        };
        if kvarts_keys::code(&name).is_some() {
            self.assign(&key, row, &name);
        }
    }

    /// give `name` to this field (or command row) and take it from everything else on the page
    fn assign(&self, key: &str, row: Option<usize>, name: &str) {
        let Some(code) = kvarts_keys::code(name) else { return };
        let reg = self.reg();
        let action = reg.field(key).and_then(|f| f.shortcut.as_deref()).and_then(Action::from_id);
        if action.as_ref().is_some_and(|a| a.component == DRAG) && kvarts_keys::mouse(name).is_none() {
            return;
        }
        // the title bar is KWin's own binding: it cannot do everything
        if kvarts_keys::title(name).is_some() && action.as_ref().and_then(|a| kvarts_keys::title_binding(name, &a.component, &a.name)).is_none() {
            *self.keys.note.borrow_mut() = (key.to_string(), tr("The title bar cannot do this"));
            return self.set_value(key, json!(self.entries(key)));
        }
        let same = |k: &str| kvarts_keys::code(k) == Some(code);
        let mut taken: Vec<String> = vec![];
        let fields: Vec<&Field> = reg.fields().filter(|f| matches!(f.kind, Kind::Shortcut | Kind::Commands)).collect();
        for f in &fields {
            let before = list(&self.value(f));
            let after: Vec<String> = if f.kind == Kind::Commands {
                before.iter().enumerate()
                    .map(|(i, l)| match l.split_once('\t') {
                        Some((k, c)) if same(k) && !(f.key == key && row == Some(i)) => {
                            taken.push(c.to_string());
                            format!("\t{c}")
                        }
                        _ => l.clone(),
                    })
                    .collect()
            } else if f.key != key {
                let kept: Vec<String> = before.iter().filter(|k| !same(k)).cloned().collect();
                if kept.len() != before.len() {
                    taken.push(f.title.get(&self.lang.borrow()));
                }
                kept
            } else {
                before.clone()
            };
            if after != before {
                self.set_value(&f.key, json!(after));
            }
        }
        // actions this page does not list; kvarts-wmd takes the key from them when the change is saved
        let listed: Vec<Action> = fields.iter().filter_map(|f| f.shortcut.as_deref().and_then(Action::from_id)).collect();
        if let Some(found) = self.keys.bus().and_then(|b| b.holders_named(code).ok()) {
            taken.extend(found.into_iter().filter(|(a, _)| a.component != OWN && !listed.contains(&Action::new(&a.component, a.name.trim_start_matches("Pointer ")))).map(|(_, title)| title));
        }
        let note = if taken.is_empty() { String::new() } else { format!("{} — {}: {}", label(name), tr("taken from"), taken.join(", ")) };
        *self.keys.note.borrow_mut() = (key.to_string(), note);

        let mut entries = self.entries(key);
        match row {
            Some(i) => {
                let Some(e) = entries.get_mut(i) else { return };
                let command = e.split_once('\t').map(|(_, c)| c).unwrap_or_default().to_string();
                *e = format!("{name}\t{command}");
            }
            None => {
                if !entries.iter().any(|k| same(k)) {
                    entries.push(name.to_string());
                }
            }
        }
        self.set_value(key, json!(entries));
    }
}
