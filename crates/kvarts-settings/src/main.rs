//! Kvarts Settings. The window is generic: pages, sections and rows all come from the settings
//! manifests (kvarts-config); this file only knows how to draw each field kind, keep unsaved edits,
//! preview the theme live and write the active profile (see kvarts_config::store).
use kvarts_keys::KeyQuery;
use kvarts_config::{Field, Kind, Registry, Resolved, Store, Themes};
use kvarts_config::i18n::{fill, tr, tr_noop, trc};
use serde_json::{json, Value as Json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

slint::include_modules!();

mod about;
mod color;
mod net;
mod page_art;
mod pick;
mod preview;
mod displays;
mod shortcuts;
mod state;
mod updates;
mod watch;

/// a section of the main area; `fold` = (what a click on the title toggles, is it open)
struct Shown {
    id: String,
    title: String,
    layout: String,
    preview: String,
    fields: Vec<Field>,
    fold: Option<(String, bool)>,
}

fn catalog_stamp() -> Option<std::time::SystemTime> {
    std::fs::metadata(kvarts_ipc::runtime_dir().join("i18n.json")).and_then(|m| m.modified()).ok()
}

type Finish = Box<dyn FnOnce(&App) + Send>;

/// how long a new screen layout may stay without being confirmed
const TRIAL: u32 = 15;

/// what the open question is about
enum Question {
    /// the window closes with changes that are not saved
    Close,
    ForgetWifi(String),
    ForgetBt(String),
    /// to the version of Kvarts before
    GoBack,
    DropProfile(String),
    /// a rice that is in use
    DropRice(String),
}

/// one line of the question before putting on a rice: settings of the user (several for colours, fonts and shape together)
struct OwnRow {
    keys: Vec<String>,
    item: OwnItem,
}

/// a battery of the machine itself; a mouse or a headset reports scope "Device"
fn has_battery(dir: &std::path::Path) -> bool {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| read(e.path().join("type")).trim() == "Battery" && read(e.path().join("scope")).trim() != "Device")
}

/// where the window's last page is kept
fn last_page_file() -> Option<std::path::PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let state = state.or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")))?;
    Some(state.join("kvarts/settings-page"))
}

/// a list field that has a row: its items are picked, not typed
fn picks(f: &Field) -> bool {
    f.source.is_some() || !f.choices.is_empty()
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// the list after "add:VALUE", "del:I", "up:I" or "down:I"; `max` = the most it holds
fn list_after(mut list: Vec<String>, op: &str, max: Option<usize>) -> Vec<String> {
    let (what, arg) = op.split_once(':').unwrap_or((op, ""));
    let at = arg.parse::<usize>().ok().filter(|i| *i < list.len());
    match what {
        "add" if !list.iter().any(|v| v == arg) && max.is_none_or(|m| list.len() < m) => list.push(arg.to_string()),
        "del" if list.len() > 1 => { if let Some(i) = at { list.remove(i); } }
        "up" => { if let Some(i) = at.filter(|i| *i > 0) { list.swap(i - 1, i); } }
        "down" => { if let Some(i) = at.filter(|i| i + 1 < list.len()) { list.swap(i, i + 1); } }
        _ => {}
    }
    list
}

/// the times offered by a list: every half hour, and the one that is set now
fn times(now: Option<&str>) -> Vec<(String, String)> {
    let mut l: Vec<String> = (0..48).map(|i| format!("{:02}:{:02}", i / 2, i % 2 * 30)).collect();
    if let Some(t) = now.filter(|t| !t.is_empty() && !l.iter().any(|x| x == t)) {
        l.push(t.to_string());
        l.sort();
    }
    l.into_iter().map(|t| (t.clone(), t)).collect()
}

struct App {
    keys: shortcuts::Keys,
    reg: RefCell<Rc<Registry>>,
    themes: RefCell<Themes>,
    lang: RefCell<String>,
    /// time of configd's catalog file when last looked at
    catalog_stamp: Cell<Option<std::time::SystemTime>>,
    /// the folders behind the galleries on screen
    watch: watch::Watch,
    net: Rc<net::NetBridge>,
    updates: updates::Updates,
    pick: pick::Pick,
    /// values the system keeps (`state` fields), as last read
    states: RefCell<HashMap<String, Json>>,
    preview: preview::Preview,
    store: RefCell<Store>,
    pending: RefCell<HashMap<String, Json>>,
    /// edits that are never saved (passwords, pickers); they feed `apply` commands
    transient: RefCell<HashMap<String, Json>>,
    done: std::sync::mpsc::Sender<String>,
    /// what to do here with the result of slow work (`in_background`)
    jobs: std::sync::mpsc::Sender<Finish>,
    /// such work is running
    busy: Cell<bool>,
    /// lists of `source` fields with the time they were read
    sources: RefCell<HashMap<String, (std::time::Instant, Vec<(String, String)>)>>,
    /// time of the settings files as last read or written here
    store_stamp: Cell<Option<std::time::SystemTime>>,
    /// file chooser results: (target, path, how long the dialog was up)
    picked: std::sync::mpsc::Sender<(String, kvarts_dialog::DialogOutcome)>,
    page: RefCell<String>,
    query: RefCell<String>,
    /// sections the user folded or unfolded, against the manifest's default
    flipped: RefCell<HashSet<String>>,
    message: RefCell<String>,
    index: RefCell<HashMap<String, (Rc<VecModel<Row>>, usize)>>,
    ui: Weak<MainWindow>,
    /// decoded previews (SVG icons, cursor frames) by path
    images: RefCell<HashMap<std::path::PathBuf, slint::Image>>,
    /// install picker: package kind, folder shown, field to select the result in
    /// the package file waiting for the answer to its permissions
    asking: RefCell<Option<String>>,
    /// the user's settings that cover the rice about to be saved, while the question is open
    own: RefCell<Vec<OwnRow>>,
    fp: RefCell<(String, String)>,
    /// Mouse page: KWin's mice (read when first needed, forgotten on a page change) and the picked one
    mice: RefCell<Option<Vec<kvarts_config::mice::Mouse>>>,
    mouse_sel: RefCell<String>,
    /// Displays page: the layout being edited, what the system has now, the selected screen
    disp: RefCell<Vec<displays::Out>>,
    disp_live: RefCell<Vec<displays::Out>>,
    disp_sel: RefCell<String>,
    /// "" = edits go to the profile (every monitor); else the id of the monitor being edited
    scope: RefCell<String>,
    monitors: RefCell<Vec<kvarts_config::monitors::Monitor>>,
    /// the question on screen
    question: RefCell<Option<Question>>,
    /// a screen layout on trial: when its time ends, and the row to redraw then
    trial: RefCell<Option<(std::time::Instant, String)>>,
    /// what is wrong with a field's value, shown under it (field key -> words)
    errors: RefCell<HashMap<String, String>>,
    /// a desktop computer has nothing to set for "on battery"
    battery: bool,
    /// the section to scroll to when the window opens ("page/section" as its argument)
    start_section: RefCell<String>,
    /// the open group of the sidebar tree; the group of the current page also shows that page while closed
    open_groups: RefCell<HashSet<String>>,
    /// the sections of the open page in the tree: (title, where a click scrolls to)
    spots: RefCell<Vec<(String, i32)>>,
    tree: Rc<VecModel<TreeItem>>,
    /// show only settings that differ from their defaults
    only_changed: Cell<bool>,
    /// drill-down extension id when configuring a specific extension on the Extensions page
    ext_detail: RefCell<String>,
    /// cached journalctl output per extension: id → (problem_key, log_text)
    ext_logs: RefCell<HashMap<String, (String, String)>>,
}

/// show a folder in the file manager, in front
fn open_folder(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    kvarts_dialog::raise_next(dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

fn downloads() -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    ["Загрузки", "Downloads"].iter().map(|d| home.join(d)).find(|p| p.is_dir()).unwrap_or(home)
}

/// card width and preview height (px) of a package gallery
fn card_dims(source: &str) -> (f32, f32) {
    match source {
        "decorations" => (236.0, 118.0),
        "panels" | "notifications" | "launchers" | "osd" | "polkit" | "session-menu" | "clipboard" | "shelves" | "recorder" | "shortcuts" | "color-pickers" | "look-switchers" | "weather" => (236.0, 110.0),
        "animations" => (180.0, 0.0),
        "icons" => (340.0, 58.0),
        "cursors" => (340.0, 52.0),
        "sounds" => (230.0, 0.0),
        "colorschemes" => (200.0, 30.0),
        "themes" => (230.0, 34.0),
        "wallpapers" => (200.0, 112.0),
        "rices" => (236.0, 148.0),         // the shape of a preview.png: 960 by 600
        _ => (220.0, 80.0),
    }
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn parse_color(s: &str) -> slint::Color {
    let h = s.trim().trim_start_matches('#');
    let p = |a: &str| u8::from_str_radix(a, 16).unwrap_or(0);
    match h.len() {
        3 => {
            let d = |i: usize| p(&h[i..i + 1].repeat(2));
            slint::Color::from_rgb_u8(d(0), d(1), d(2))
        }
        6 => slint::Color::from_rgb_u8(p(&h[0..2]), p(&h[2..4]), p(&h[4..6])),
        8 => slint::Color::from_argb_u8(p(&h[6..8]), p(&h[0..2]), p(&h[2..4]), p(&h[4..6])),
        _ => slint::Color::from_rgb_u8(255, 0, 255),
    }
}

/// JSON equality that treats 0 and 0.0 as the same number
/// `pending` key of a setting of one mouse (a `live` field)
fn mouse_key(mouse: &str, prop: &str) -> String {
    format!("mouse\u{1}{mouse}\u{1}{prop}")
}

fn split_mouse_key(k: &str) -> Option<(&str, &str)> {
    k.strip_prefix("mouse\u{1}")?.split_once('\u{1}')
}

/// `pending` key of an edit that goes to one monitor's layer
use kvarts_config::store::{monitor_key as mon_key, split_monitor_key as split_mon_key};

fn same_value(a: &Json, b: &Json) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

const BUTTON_KINDS: [&str; 11] = ["close", "minimize", "maximize", "menu", "appmenu", "pin", "above", "below", "shade", "help", "spacer"];

fn btn_glyph(c: &str) -> &'static str {
    match c {
        "close" => "✕", "minimize" => "−", "maximize" => "□", "pin" => "●", "above" => "▲", "below" => "▼",
        "shade" => "⌃", "help" => "?", "menu" => "≡", "appmenu" => "☰", "spacer" => "␣", _ => "·",
    }
}

/// "a,b|c|d" -> [[a,b],[c],[d]]
fn split_parts(s: &str) -> Vec<String> {
    s.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

/// Dividers and spacers may stand in the panel any number of times, every other part once.
fn repeats(part: &str) -> bool {
    part == "|" || part == "spacer"
}

/// "move:FROM:TO" (TO = the gap before that item, 0..=len), "del:INDEX", "add:NAME"
fn edit_parts(list: &mut Vec<String>, op: &str) {
    let p: Vec<&str> = op.splitn(3, ':').collect();
    let num = |i: usize| p.get(i).and_then(|s| s.parse::<usize>().ok());
    match p[0] {
        "move" => {
            let (Some(from), Some(to)) = (num(1), num(2)) else { return };
            if from >= list.len() {
                return;
            }
            let item = list.remove(from);
            let to = if from < to { to - 1 } else { to };
            list.insert(to.min(list.len()), item);
        }
        "del" => {
            if let Some(i) = num(1).filter(|&i| i < list.len()) {
                list.remove(i);
            }
        }
        "add" => {
            if let Some(name) = p.get(1).filter(|n| repeats(n) || !list.iter().any(|x| x == *n)) {
                list.push(name.to_string());
            }
        }
        _ => {}
    }
}

/// the most days a month (1–12) ever has
fn month_days(month: u32) -> u32 {
    match month { 2 => 29, 4 | 6 | 9 | 11 => 30, _ => 31 }
}

#[cfg(test)]
mod parts_tests {
    use super::{edit_parts, split_parts};

    #[test]
    fn parts_are_moved_removed_and_added() {
        let mut l = split_parts("menu, |,tasks,clock");
        for (op, want) in [
            ("move:0:3", "|,tasks,menu,clock"),
            ("move:3:0", "clock,|,tasks,menu"),
            ("move:1:99", "clock,tasks,menu,|"),
            ("del:1", "clock,menu,|"),
            ("add:|", "clock,menu,|,|"),
            ("add:clock", "clock,menu,|,|"),
            ("add:tray", "clock,menu,|,|,tray"),
            ("move:9:0", "clock,menu,|,|,tray"),
        ] {
            edit_parts(&mut l, op);
            assert_eq!(l.join(","), want, "{op}");
        }
    }
}

/// What a field fed by a source shows when nothing is stored. A list shows its default as a whole. A single
/// value is the default if the source lists it (also as `en_US.utf8` for `en_US.UTF-8`), else the first entry.
fn unset_from_source(f: &Field, default: Json, list: &[(String, String)]) -> Json {
    if f.kind == Kind::List {
        return default;
    }
    let d = default.as_str().unwrap_or("");
    let norm = |s: &str| s.to_lowercase().replace("utf-8", "utf8");
    list.iter()
        .find(|(v, _)| v == d)
        .or_else(|| list.iter().find(|(v, _)| !d.is_empty() && norm(v) == norm(d)))
        .or_else(|| if d.is_empty() && f.choices.iter().any(|c| c.value.is_empty()) { None } else { list.first() })
        .map(|(v, _)| json!(v))
        .unwrap_or_else(|| json!(d))
}

fn split_zones(s: &str) -> [Vec<String>; 3] {
    let mut it = s.split('|');
    let mut z = |_: usize| it.next().map(|p| p.split(',').map(str::trim).filter(|c| !c.is_empty()).map(str::to_owned).collect()).unwrap_or_default();
    [z(0), z(1), z(2)]
}

/// words a person may look for that the page's titles do not hold, in English and in the window's language
fn page_words(id: &str) -> String {
    let words = match id {
        "displays" => tr_noop("screen monitor display resolution refresh rate scale rotation brightness HDR"),
        "wifi" => tr_noop("network internet wireless Wi-Fi password"),
        "updates" => tr_noop("version upgrade new release packages rollback GitHub"),
        "bluetooth" => tr_noop("headphones speaker keyboard mouse pairing devices"),
        _ => return String::new(),
    };
    format!("{words} {}", tr(words))
}

fn page_def_fields(p: Option<&kvarts_config::PageDef>) -> Vec<&Field> {
    p.map(|p| p.sections.iter().flat_map(|s| s.field.iter()).collect()).unwrap_or_default()
}

/// the picture of a page; one that names none (a page of an extension) gets a common one
fn page_icon(p: &kvarts_config::Page) -> &str {
    p.icon.as_deref().unwrap_or("applications-other")
}

/// Bring the sidebar tree to `new`. A row keeps its place by what it is, not by its number: what stays keeps its focus and
/// only what really opens or closes moves. Sections of a page that was left stay as folded rows; true: there are some to take out later.
fn sync_tree(model: &VecModel<TreeItem>, new: Vec<TreeItem>) -> bool {
    let key = |r: &TreeItem| (r.kind, r.id.clone(), if r.kind == 2 { r.title.clone() } else { Default::default() }, r.spot);
    let keys: HashSet<_> = new.iter().map(key).collect();
    let (mut i, mut left) = (0, false);
    for item in new {
        while let Some(old) = model.row_data(i).filter(|old| !keys.contains(&key(old))) {
            if old.kind == 2 {
                left = true;
                model.set_row_data(i, TreeItem { shown: false, ..old });
                i += 1;
            } else {
                model.remove(i);
            }
        }
        match model.row_data(i) {
            Some(old) if old == item => {}
            Some(old) if key(&old) == key(&item) => model.set_row_data(i, item),
            _ => model.insert(i, item),
        }
        i += 1;
    }
    while let Some(old) = model.row_data(i) {
        if old.kind == 2 && !keys.contains(&key(&old)) {
            left = true;
            model.set_row_data(i, TreeItem { shown: false, ..old });
            i += 1;
        } else {
            model.remove(i);
        }
    }
    left
}

/// 1 → "I", 14 → "XIV"; 0 → ""
fn roman(mut n: usize) -> String {
    const R: [(usize, &str); 13] = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (v, s) in R {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v:.1}") }
}

fn is_theme_override(key: &str) -> bool {
    key.starts_with("theme.colors.") || key.starts_with("theme.fonts.") || key.starts_with("theme.shape.")
}

impl App {
    // ---- values -------------------------------------------------------------------------
    /// the picked mouse (the first one until another is picked); `None` = there is none
    fn with_mouse<R>(&self, f: impl FnOnce(&mut kvarts_config::mice::Mouse) -> R) -> Option<R> {
        let mut cache = self.mice.borrow_mut();
        let mice = cache.get_or_insert_with(kvarts_config::mice::list);
        let sel = self.mouse_sel.borrow();
        let i = mice.iter().position(|m| m.id == *sel).unwrap_or(0);
        mice.get_mut(i).map(f)
    }

    fn live_value(&self, prop: &str) -> Option<Json> {
        match prop {
            "device" => self.with_mouse(|m| json!(m.id)),
            p => {
                let id = self.with_mouse(|m| m.id.clone())?;
                let edit = self.pending.borrow().get(&mouse_key(&id, p)).cloned();
                edit.or_else(|| self.with_mouse(|m| m.get(p)).flatten())
            }
        }
    }

    /// picking the device is immediate; its settings are unsaved edits until Save, as everywhere
    fn live_stage(&self, prop: &str, v: Json) {
        if prop == "device" {
            *self.mouse_sel.borrow_mut() = v.as_str().unwrap_or("").to_string();
            return;
        }
        let Some((id, now)) = self.with_mouse(|m| m.get(prop).map(|now| (m.id.clone(), now))).flatten() else { return };
        let key = mouse_key(&id, prop);
        if same_value(&v, &now) { self.pending.borrow_mut().remove(&key); } else { self.pending.borrow_mut().insert(key, v); }
    }

    /// writes one saved edit to its mouse; false = the mouse is gone or KWin refused
    fn live_save(&self, mouse: &str, prop: &str, v: &Json) -> bool {
        let mut cache = self.mice.borrow_mut();
        let mice = cache.get_or_insert_with(kvarts_config::mice::list);
        mice.iter_mut().find(|m| m.id == mouse).is_some_and(|m| m.set(prop, v))
    }

    fn reg(&self) -> Rc<Registry> {
        self.reg.borrow().clone()
    }

    /// Re-read settings manifests (including newly installed/removed/edited package `settings.toml`) live without restarting Settings.
    fn reload_registry(&self) {
        let mut reg = Registry::load();
        add_palette_section(&mut reg, &self.themes.borrow());
        let st = self.store.borrow();
        shortcuts::add_system_sections(&mut reg, &|k| st.get(k).is_some());
        drop(st);
        *self.reg.borrow_mut() = Rc::new(reg);
    }

    fn lookup(&self, key: &str) -> Option<Json> {
        let reg = self.reg();
        if let Some(s) = reg.field(key).and_then(|f| f.state.as_deref()) {
            return self.state_value(s);
        }
        if let Some(p) = reg.field(key).and_then(|f| f.live.as_deref()) {
            return self.live_value(p);
        }
        if let Some(m) = self.on_monitor(key) {
            match self.pending.borrow().get(&mon_key(&m, key)) {
                Some(Json::Null) => {}
                Some(v) => return Some(v.clone()),
                None => {
                    if let Some(v) = self.store.borrow().get_monitor(&reg, &m, key) {
                        return Some(v);
                    }
                }
            }
        }
        self.lookup_everywhere(key)
    }

    /// the monitor being edited, if `key` may differ per monitor
    fn on_monitor(&self, key: &str) -> Option<String> {
        let m = self.scope.borrow();
        (!m.is_empty() && self.reg().field(key).is_some_and(|f| f.per_monitor())).then(|| m.clone())
    }

    /// does the edited monitor have (or get) a value of its own for `key`?
    fn monitor_owns(&self, key: &str) -> bool {
        let Some(m) = self.on_monitor(key) else { return false };
        match self.pending.borrow().get(&mon_key(&m, key)) {
            Some(v) => !v.is_null(),
            None => self.store.borrow().get_monitor(&self.reg(), &m, key).is_some(),
        }
    }

    /// the profile's value, whatever monitor is being edited
    fn value_everywhere(&self, f: &Field) -> Json {
        self.lookup_everywhere(&f.key).filter(|v| !(matches!(f.kind, Kind::Color) && v == "")).unwrap_or_else(|| self.default_for(f))
    }

    /// What a `source` offers. One page asks for the same list several times, and some run a program (`pw-dump`).
    fn source_list(&self, src: &str) -> Vec<(String, String)> {
        if let Some(key) = src.strip_prefix("times:") {
            let set = self.pending.borrow().get(key).cloned().or_else(|| self.store.borrow().get(key));
            return times(set.as_ref().and_then(|v| v.as_str()));
        }
        const FRESH: std::time::Duration = std::time::Duration::from_secs(2);
        if let Some((at, l)) = self.sources.borrow().get(src) {
            if at.elapsed() < FRESH {
                return l.clone();
            }
        }
        let l = kvarts_config::source::list(src);
        self.sources.borrow_mut().insert(src.to_string(), (std::time::Instant::now(), l.clone()));
        l
    }

    fn lookup_everywhere(&self, key: &str) -> Option<Json> {
        let reg = self.reg();
        let f = reg.field(key);
        let hit = self.pending.borrow().get(key).cloned()
            .or_else(|| self.transient.borrow().get(key).cloned())
            .or_else(|| self.store.borrow().get(key));
        match (hit, f) {
            (Some(v), _) => Some(v),
            (None, Some(f)) if f.source.is_some() => {
                let list = f.source.as_deref().map(|s| self.source_list(s)).unwrap_or_default();
                Some(unset_from_source(f, self.default_for(f), &list))
            }
            _ => None,
        }
    }

    fn resolved(&self) -> Resolved {
        self.themes.borrow().resolve_with(&|k| self.kept(k))
    }

    /// the unsaved or the stored value and nothing else, on all monitors or (`mon_key`) on one: what a theme is made from
    fn kept(&self, key: &str) -> Option<Json> {
        self.pending.borrow().get(key).cloned().or_else(|| self.store.borrow().look(key)).filter(|v| !v.is_null())
    }

    /// what the value is when the user has not overridden it
    fn default_for(&self, f: &Field) -> Json {
        if let Some(s) = f.state.as_deref() {
            return self.state_value(s).unwrap_or(Json::Null);
        }
        if let Some(p) = f.live.as_deref() {
            let v = if p == "device" { self.live_value(p) } else { self.with_mouse(|m| m.default_of(p)).flatten() };
            return v.unwrap_or_else(|| Registry::default_of(f));
        }
        if is_theme_override(&f.key) {
            let t = self.themes.borrow();
            // the wallpaper's colours are what a colour goes back to, when the theme takes them
            let base = t.resolve_with(&|k| if is_theme_override(k) { None } else { self.kept(k) });
            let rest = f.key.trim_start_matches("theme.");
            let (group, name) = rest.split_once('.').unwrap_or(("", ""));
            return match group {
                "colors" => base.colors.get(name).map(|c| json!(c)).unwrap_or(json!("")),
                "fonts" => base.fonts.get(name).map(|c| json!(c)).unwrap_or(json!("")),
                _ => {
                    let v = base.shape.get(name).copied().unwrap_or(0.0);
                    // a shape picked from a list is kept as the text of the choice
                    if f.kind == Kind::Choice { json!(v.to_string()) } else { json!(v) }
                }
            };
        }
        // a KWin action without a default of ours: the keys it had before Kvarts touched it
        if f.kind == Kind::Shortcut && (f.default.is_none() || !f.shortcut.as_deref().is_some_and(|s| s.starts_with("kvarts/"))) {
            return self.present_keys(f);
        }
        // the chosen rice and theme may give this setting their own default
        self.themes.borrow().default_of(&|k| self.kept(k), &f.key).unwrap_or_else(|| Registry::default_of(f))
    }

    fn value(&self, f: &Field) -> Json {
        // a config written by hand may have the number of a choice instead of its text
        let as_kept = |v: Json| if f.kind == Kind::Choice && v.is_number() { json!(v.as_f64().unwrap_or(0.0).to_string()) } else { v };
        self.lookup(&f.key).map(as_kept).filter(|v| !(matches!(f.kind, Kind::Color) && v == "")).unwrap_or_else(|| self.default_for(f))
    }

    fn is_blank_override(f: &Field, v: &Json) -> bool {
        is_theme_override(&f.key) && matches!(f.kind, Kind::Color | Kind::Text | Kind::Font) && v.as_str() == Some("")
    }

    /// the name a monitor has in the page's monitor chips
    fn monitor_name(&self, id: &str) -> String {
        match self.monitors.borrow().iter().find(|m| m.id == id) {
            Some(m) if !m.title.trim().is_empty() => format!("{} · {}", m.title.trim(), m.connector),
            Some(m) => m.connector.clone(),
            None => id.to_string(),
        }
    }

    /// "All monitors" mode: a line for every monitor with a value of its own for `f`, so a change here
    /// is not silently hidden by it (unsaved edits count, like in the monitor's own page)
    fn override_hints(&self, f: &Field) -> Vec<Choice> {
        if !self.scope.borrow().is_empty() || !f.per_monitor() {
            return vec![];
        }
        let mut own: std::collections::BTreeMap<String, Json> = self.store.borrow().monitor_overrides(&self.reg(), &f.key).into_iter().collect();
        for (k, v) in self.pending.borrow().iter() {
            if let Some((m, _)) = split_mon_key(k).filter(|(_, key)| *key == f.key) {
                if v.is_null() { own.remove(m); } else { own.insert(m.to_string(), v.clone()); }
            }
        }
        own.into_iter()
            .map(|(m, v)| {
                let shown = match (&f.kind, v.as_str()) {
                    (Kind::Choice, Some(s)) => f.choices.iter().find(|c| c.value == s).map(|c| c.label.get(&self.lang.borrow())).unwrap_or_else(|| s.to_string()),
                    (_, Some(s)) => s.to_string(),
                    _ => v.to_string(),
                };
                let line = fill(&tr("{monitor}: own value “{value}”"), &[("monitor", &self.monitor_name(&m)), ("value", &shown)]);
                Choice { value: ss(mon_key(&m, &f.key)), label: ss(line), ..Default::default() }
            })
            .collect()
    }

    // ---- model building -------------------------------------------------------------------
    /// has the user changed this setting: not its default, or a value of the monitor being edited
    fn differs(&self, f: &Field) -> bool {
        if f.state.is_some() || matches!(f.kind, Kind::Action | Kind::Displays | Kind::Info) {
            return false;
        }
        if f.kind == Kind::Color && f.inherit.is_some() {
            return self.value(f).as_str().is_some_and(|s| !s.is_empty());
        }
        if self.on_monitor(&f.key).is_some() {
            return self.monitor_owns(&f.key);
        }
        self.lookup(&f.key).is_some_and(|c| c != self.default_for(f) && !Self::is_blank_override(f, &c) && c != json!(""))
    }

    fn make_row(&self, f: &Field) -> Row {
        let v = self.value(f);
        let cur = self.lookup(&f.key);
        let base = self.default_for(f);
        let mut row = Row {
            key: ss(&f.key),
            title: ss(f.title.get(&self.lang.borrow())),
            desc: ss(f.desc.as_ref().map(|d| d.get(&self.lang.borrow())).unwrap_or_default()),
            changed: self.pending.borrow().contains_key(&self.pkey(&f.key)),
            overridden: self.differs(f),
            hints: ModelRc::from(Rc::new(VecModel::from(self.override_hints(f)))),
            error: ss(self.errors.borrow().get(&f.key).map(String::as_str).unwrap_or_default()),
            ..Default::default()
        };
        if self.state_row(f, &mut row) {
            return row;
        }
        let min = f.min.unwrap_or(0.0);
        let max = f.max.unwrap_or(100.0);
        let unit = f.unit.clone().unwrap_or_default();
        match f.kind {
            Kind::Toggle => {
                row.kind = ss("toggle");
                row.on = v.as_bool().unwrap_or(false);
            }
            Kind::Choice => {
                row.kind = ss("choice");
                let cur = v.as_str().unwrap_or("").to_string();
                let mut choices: Vec<Choice> = f
                    .choices
                    .iter()
                    .map(|c| Choice { value: ss(&c.value), label: ss(c.label.get(&self.lang.borrow())), ..Default::default() })
                    .collect();
                if let Some(src) = &f.source {
                    let dynamic = self.source_list(src);
                    if dynamic.is_empty() && choices.is_empty() {
                        choices.push(Choice { value: ss(""), label: ss(tr("— nothing found —")), ..Default::default() });
                    }
                    choices.extend(dynamic.into_iter().map(|(v, l)| Choice { value: ss(v), label: ss(l), ..Default::default() }));
                }
                if f.live.as_deref() == Some("device") {
                    self.with_mouse(|_| ());
                    let mice = self.mice.borrow();
                    choices.extend(mice.iter().flatten().map(|m| Choice { value: ss(&m.id), label: ss(&m.name), ..Default::default() }));
                    if choices.is_empty() {
                        choices.push(Choice { value: ss(""), label: ss(tr("— nothing found —")), ..Default::default() });
                    }
                }
                // nothing to choose from: a plain note, not a lone pressed button
                if choices.len() == 1 && choices[0].value.is_empty() {
                    row.kind = ss("info");
                    row.display = choices[0].label.clone();
                    return row;
                }
                row.label = choices.iter().find(|c| c.value == cur.as_str()).map(|c| c.label.clone()).unwrap_or_default();
                row.choices = ModelRc::from(Rc::new(VecModel::from(choices)));
                row.text = ss(cur);
            }
            Kind::Gallery => {
                // global themes: cards with the theme's colours
                row.kind = ss("packages");
                row.text = ss(v.as_str().unwrap_or(""));
                let themes = self.themes.borrow();
                let user = kvarts_config::theme::user_dir();
                let cards: Vec<Card> = themes
                    .list
                    .iter()
                    .filter(|t| !themes.is_light_half(&t.id))
                    .map(|t| {
                        let r = themes.resolve_with(&|k| if k == "theme.name" { Some(json!(t.id)) } else { None });
                        let sw: Vec<slint::Color> = ["well", "paper", "plate", "ink", "accent", "red", "gold"].iter().map(|k| parse_color(r.color(k))).collect();
                        let name = t.meta.name.get(&self.lang.borrow());
                        Card {
                            value: ss(&t.id),
                            label: ss(if name.is_empty() { t.id.clone() } else { name }),
                            desc: ss(t.meta.description.as_ref().map(|d| d.get(&self.lang.borrow())).unwrap_or_default()),
                            sw: ModelRc::from(Rc::new(VecModel::from(sw))),
                            removable: user.join(format!("{}.toml", t.id)).is_file(),
                            ..Default::default()
                        }
                    })
                    .collect();
                let (cw, ph) = card_dims("themes");
                row.cards = ModelRc::from(Rc::new(VecModel::from(cards)));
                row.cw = cw;
                row.ph = ph;
            }
            Kind::Packages => {
                row.kind = ss("packages");
                row.text = ss(v.as_str().unwrap_or(""));
                let src = f.source.clone().unwrap_or_default();
                if src == "catalog" {
                    let lock = kvarts_config::exchange::Lockfile::load();
                    let cards: Vec<Card> = match kvarts_config::exchange::load_catalog() {
                        Some(cat) => {
                            if !cat.catalog.name.is_empty() {
                                row.label = ss(format!("{} · {} {}", cat.catalog.name, cat.packages.len(), tr("packages")));
                            }
                            cat.packages
                                .into_iter()
                                .map(|p| {
                                    let installed = lock.packages.iter().any(|l| l.id == p.id && l.source == p.source);
                                    let title = if p.name.is_empty() { p.id.clone() } else { p.name.clone() };
                                    let label = if p.version.is_empty() { title } else { format!("{title} {}", p.version) };
                                    let mut parts = vec![format!("[{}]", p.slot)];
                                    if installed {
                                        parts.push(tr("Installed"));
                                    }
                                    if !p.author.is_empty() {
                                        parts.push(p.author.clone());
                                    }
                                    if !p.description.is_empty() {
                                        parts.push(p.description.clone());
                                    }
                                    Card {
                                        value: ss(&p.source),
                                        label: ss(&label),
                                        desc: ss(&parts.join(" · ")),
                                        ..Default::default()
                                    }
                                })
                                .collect()
                        }
                        None => {
                            row.label = ss(tr("No catalog synced yet. Set a git URL above and click Sync catalog."));
                            Vec::new()
                        }
                    };
                    let (cw, ph) = (260.0, 0.0);
                    row.cards = ModelRc::from(Rc::new(VecModel::from(cards)));
                    row.cw = cw;
                    row.ph = ph;
                } else {
                let mut cards: Vec<Card> = kvarts_config::packages::cards(&src).into_iter().map(|c| self.card(c)).collect();
                // the Kvarts colour scheme is the current theme: show its colours
                if src == "colorschemes" {
                    if let Some(c) = cards.iter_mut().find(|c| c.value == "kvarts") {
                        let r = self.resolved();
                        let sw: Vec<slint::Color> = ["well", "sheet", "button", "ink", "accent", "red"].iter().map(|k| parse_color(r.color(k))).collect();
                        c.sw = ModelRc::from(Rc::new(VecModel::from(sw)));
                    }
                }
                if src == "wallpapers" {
                    let well = parse_color(self.resolved().color("well"));
                    for c in cards.iter_mut() {
                        c.cover = true;
                        if c.value.is_empty() {
                            c.sw = ModelRc::from(Rc::new(VecModel::from(vec![well])));
                        }
                    }
                }
                if kvarts_config::packages::SHELL_KINDS.contains(&src.as_str()) {
                    let dir = kvarts_config::packages::list(&src).into_iter().find(|(id, _, _)| id == v.as_str().unwrap_or("")).map(|(_, dir, _)| dir);
                    if let Some(m) = dir.and_then(|d| kvarts_config::manifest::Manifest::read(&d)).filter(|m| !m.permissions.is_empty()) {
                        let asks = fill(&tr("The chosen package may: {list}."), &[("list", &kvarts_config::manifest::permission_list(&m.permissions, &self.lang.borrow()))]);
                        row.desc = ss(format!("{} {asks}", row.desc).trim());
                    }
                }
                // the chosen package does not run: say why the default does (docs/ARCHITECTURE.md §7)
                if let Some(slot) = kvarts_config::slots::Slots::load().by_kind(&src).filter(|s| matches!(s.instances, kvarts_config::slots::Instances::One | kvarts_config::slots::Instances::Monitor)) {
                    let r = kvarts_config::slots::resolve(slot, v.as_str().unwrap_or(""));
                    if !r.fallback_from.is_empty() {
                        let name = kvarts_config::packages::cards(&src).into_iter().find(|c| c.id == r.fallback_from).map(|c| c.name).filter(|n| !n.is_empty()).unwrap_or(r.fallback_from.clone());
                        row.label = ss(if r.disabled {
                            fill(&tr("Using the default: {name} was disabled — {reason}"), &[("name", &name), ("reason", &r.reason)])
                        } else {
                            fill(&tr("Using the default: {name} cannot run — {reason}"), &[("name", &name), ("reason", &r.reason)])
                        });
                        if r.disabled {
                            row.button = ss(tr("Enable again"));
                        }
                    } else if slot.process {
                        let dir = kvarts_config::packages::list(&src).into_iter().find(|(id, _, _)| id == v.as_str().unwrap_or("")).map(|(_, dir, _)| dir);
                        if let Some(err) = dir.and_then(|d| slot_runtime_error(&slot.id, &d)) {
                            row.label = ss(tr("This package reported an error recently. It keeps running, but a part of it may not work."));
                            row.detail = ss(err);
                        }
                    }
                }
                let (cw, ph) = card_dims(&src);
                // parts of the desktop with a picture: the chosen one is drawn large
                if ph >= 100.0 && src != "wallpapers" {
                    if let Some(c) = cards.iter().find(|c| c.value.as_str() == v.as_str().unwrap_or("")) {
                        row.chosen = c.clone();
                    }
                }
                row.cards = ModelRc::from(Rc::new(VecModel::from(cards)));
                row.cw = cw;
                row.ph = ph;
                }
            }
            Kind::Password => {
                row.kind = ss("password");
                row.text = ss(v.as_str().unwrap_or(""));
            }
            // a font field can be typed or chosen in the shell's font window ("…")
            Kind::Text | Kind::Font => {
                row.kind = ss("text");
                if f.browse.is_some() || f.kind == Kind::Font {
                    row.button = ss("…");
                }
                if is_theme_override(&f.key) {
                    row.text = ss(cur.as_ref().and_then(|c| c.as_str()).unwrap_or(""));
                    row.label = ss(base.as_str().unwrap_or(""));
                } else {
                    row.text = ss(v.as_str().unwrap_or(""));
                }
            }
            Kind::Color => {
                row.kind = ss("color");
                row.text = ss(cur.as_ref().and_then(|c| c.as_str()).unwrap_or(""));
                row.label = ss(base.as_str().unwrap_or(""));
                // empty = follows a theme colour: show that one
                let shown = self.shown_color(f);
                if row.label.is_empty() && f.inherit.is_some() {
                    row.label = ss(&shown);
                }
                row.color = parse_color(&shown);
            }
            Kind::Buttons => {
                row.kind = ss("buttons");
                let s = v.as_str().unwrap_or("||").to_string();
                let zones = split_zones(&s);
                let mk = |codes: &Vec<String>| -> ModelRc<Choice> {
                    ModelRc::from(Rc::new(VecModel::from(codes.iter().map(|c| Choice { value: ss(c), label: ss(self.btn_name(c)), desc: ss(btn_glyph(c)), ..Default::default() }).collect::<Vec<_>>())))
                };
                let used: Vec<&String> = zones.iter().flatten().collect();
                let pool: Vec<String> = BUTTON_KINDS.iter().map(|s| s.to_string()).filter(|k| k == "spacer" || !used.contains(&k)).collect();
                let half = pool.len().div_ceil(2);
                row.z1 = mk(&zones[0]);
                row.z2 = mk(&zones[1]);
                row.z3 = mk(&zones[2]);
                row.choices = mk(&pool[..half].to_vec());
                row.choices2 = mk(&pool[half..].to_vec());
                row.label = ss(tr("Drag buttons onto the title bar, or off it to remove. Click a button below to add it on the right."));
            }
            Kind::Parts => {
                row.kind = ss("parts");
                let list = split_parts(v.as_str().unwrap_or(""));
                let mut known: Vec<(String, String)> = f.choices.iter().map(|c| (c.value.clone(), c.label.get(&self.lang.borrow()))).collect();
                for c in kvarts_config::packages::cards("panel-parts") {
                    if !known.iter().any(|(id, _)| *id == c.id) {
                        known.push((c.id, c.name));
                    }
                }
                let mk = |id: &str, name: &str| Choice { value: ss(id), label: ss(name), ..Default::default() };
                let current: Vec<Choice> = list.iter().map(|p| mk(p, known.iter().find(|(id, _)| id == p).map_or(p.as_str(), |(_, n)| n.as_str()))).collect();
                let pool: Vec<Choice> = known.iter().filter(|(id, _)| repeats(id) || !list.contains(id)).map(|(id, n)| mk(id, n)).collect();
                row.z1 = ModelRc::from(Rc::new(VecModel::from(current)));
                // Slint has no flow layout, so the pool is dealt into four columns
                let col = |n: usize| ModelRc::from(Rc::new(VecModel::from(pool.iter().skip(n).step_by(4).cloned().collect::<Vec<_>>())));
                row.choices = col(0);
                row.choices2 = col(1);
                row.z2 = col(2);
                row.z3 = col(3);
                row.label = ss(tr("Top to bottom here is left to right on the panel. Drag to reorder, ✕ removes; click a part below to add it."));
            }
            Kind::Number | Kind::Slider => {
                row.kind = ss(if f.kind == Kind::Slider { "slider" } else { "number" });
                let n = v.as_f64().unwrap_or(min);
                row.display = ss(show_amount(n, &unit));
                row.frac = if max > min { ((n - min) / (max - min)).clamp(0.0, 1.0) as f32 } else { 0.0 };
                // an arrow moves by one step of the field, or `slide` would round it back
                row.kstep = if max > min { (f.step.unwrap_or(1.0) / (max - min)) as f32 } else { 0.0 };
            }
            Kind::Binds => {
                row.kind = ss("binds");
                let mk = |cs: &Vec<kvarts_config::Choice>| -> Vec<Choice> {
                    cs.iter().map(|c| Choice { value: ss(&c.value), label: ss(c.label.get(&self.lang.borrow())), ..Default::default() }).collect()
                };
                let (trig, acts) = (mk(&f.choices), mk(&f.actions));
                let label = |cs: &Vec<Choice>, v: &str| cs.iter().find(|c| c.value == v).map(|c| c.label.clone()).unwrap_or_else(|| ss(v));
                let items: Vec<BindItem> = v
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|p| p.split_once('='))
                    .map(|(t, a)| BindItem { t: ss(t), tl: label(&trig, t), a: ss(a), al: label(&acts, a), ..Default::default() })
                    .collect();
                row.choices = ModelRc::from(Rc::new(VecModel::from(trig)));
                row.choices2 = ModelRc::from(Rc::new(VecModel::from(acts)));
                row.items = ModelRc::from(Rc::new(VecModel::from(items)));
                row.button = ss(tr("+ Add bind"));
            }
            Kind::Shortcut => self.shortcut_row(f, &v, &mut row),
            Kind::Commands => self.commands_row(f, &v, &mut row),
            Kind::Apps => {
                row.kind = ss("apps");
                let off: Vec<&str> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                let mut apps: Vec<(String, String)> = kvarts_config::notify_apps::load().into_iter().collect();
                apps.sort_by_key(|(_, name)| name.to_lowercase());
                let items: Vec<BindItem> = apps
                    .into_iter()
                    .map(|(id, name)| BindItem { a: ss(if off.contains(&id.as_str()) { "" } else { "on" }), t: ss(id), tl: ss(name), ..Default::default() })
                    .collect();
                row.text = ss(tr("No app has sent a notification yet."));
                row.items = ModelRc::from(Rc::new(VecModel::from(items)));
            }
            Kind::Extensions => {
                row.kind = ss("extensions");
                let exts = self.build_ext_items(&v);
                row.exts = ModelRc::from(Rc::new(VecModel::from(exts)));
            }
            Kind::Displays => self.displays_row(&mut row),
            Kind::List if picks(f) => {
                row.kind = ss("list");
                let all = self.picked_from(f);
                let chosen = strings(&v);
                let name = |v: &str| all.iter().find(|c| c.0 == v).map_or_else(|| v.to_string(), |c| c.1.clone());
                let items: Vec<BindItem> = chosen.iter().map(|v| BindItem { t: ss(v), tl: ss(name(v)), ..Default::default() }).collect();
                let full = f.max.is_some_and(|m| chosen.len() >= m as usize);
                let left: Vec<Choice> = all.into_iter().filter(|c| !full && !chosen.contains(&c.0)).map(|(v, l)| Choice { value: ss(v), label: ss(l), ..Default::default() }).collect();
                row.items = ModelRc::from(Rc::new(VecModel::from(items)));
                row.choices = ModelRc::from(Rc::new(VecModel::from(left)));
                row.button = ss(tr("+ Add"));
            }
            Kind::Data | Kind::Header | Kind::App | Kind::Icon | Kind::List => {} // no row: kept values, what only widget options have, lists that are typed
            Kind::Info => {
                row.kind = ss("info");
                row.display = ss(about::value(&f.key));
            }
            Kind::Action => {
                row.kind = ss("action");
                row.button = ss(f.button.as_ref().map(|b| b.get(&self.lang.borrow())).unwrap_or_else(|| f.title.get(&self.lang.borrow())));
            }
        }
        row
    }

    // ---- displays ---------------------------------------------------------------------------
    fn displays_row(&self, row: &mut Row) {
        row.kind = ss("displays");
        // read the system's layout unless the user is in the middle of editing one
        if self.disp.borrow().is_empty() || *self.disp.borrow() == *self.disp_live.borrow() {
            let live = displays::read();
            *self.disp.borrow_mut() = live.clone();
            *self.disp_live.borrow_mut() = live;
        }
        let outs = self.disp.borrow();
        if outs.is_empty() {
            return;
        }
        let mut sel = self.disp_sel.borrow().clone();
        if !outs.iter().any(|o| o.name == sel) {
            sel = outs[0].name.clone();
            *self.disp_sel.borrow_mut() = sel.clone();
        }
        let (mut bw, mut bh) = (1, 1);
        let mons: Vec<Mon> = outs
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let (w, h) = o.logical();
                if o.enabled {
                    bw = bw.max(o.x + w);
                    bh = bh.max(o.y + h);
                }
                let px = o.cur().map(|m| format!("{}×{}", m.w, m.h)).unwrap_or_default();
                Mon {
                    name: ss(&o.name),
                    title: ss(&o.title),
                    sub: ss(if o.enabled { format!("({px})") } else { tr("(off)") }),
                    n: i as i32 + 1,
                    x: o.x as f32,
                    y: o.y as f32,
                    w: w as f32,
                    h: h as f32,
                    sel: o.name == sel,
                    enabled: o.enabled,
                    primary: o.priority == 1,
                }
            })
            .collect();
        // switched-off screens sit after the others, so they can still be picked
        let mut mons = mons;
        let mut tail = bw as f32 + 80.0;
        for (m, o) in mons.iter_mut().zip(outs.iter()) {
            if !o.enabled {
                m.x = tail;
                m.y = 0.0;
                tail += m.w + 80.0;
            }
        }
        let bw = mons.iter().map(|m| m.x + m.w).fold(bw as f32, f32::max);
        let o = outs.iter().find(|o| o.name == sel).unwrap();
        row.mons = ModelRc::from(Rc::new(VecModel::from(mons)));
        row.bw = bw;
        row.bh = bh as f32;
        row.on = o.enabled;
        row.primary = o.priority == 1;
        row.dirty = *outs != *self.disp_live.borrow();
        let cur = o.cur().cloned();
        let res: Vec<Choice> = o
            .sizes()
            .into_iter()
            .map(|(w, h)| Choice { value: ss(format!("{w}x{h}")), label: ss(format!("{w} × {h}")), ..Default::default() })
            .collect();
        row.choices = ModelRc::from(Rc::new(VecModel::from(res)));
        if let Some(c) = &cur {
            row.text = ss(format!("{}x{}", c.w, c.h));
            row.label = ss(format!("{} × {}", c.w, c.h));
            row.button = ss(format!("{:.0} {}", c.hz, tr("Hz")));
        }
        let rates: Vec<Choice> = o
            .rates()
            .into_iter()
            .map(|hz| Choice { value: ss(format!("{hz:.3}")), label: ss(if (hz - hz.round()).abs() < 0.05 { format!("{hz:.0} {}", tr("Hz")) } else { format!("{hz:.2} {}", tr("Hz")) }), ..Default::default() })
            .collect();
        row.choices2 = ModelRc::from(Rc::new(VecModel::from(rates)));
        row.frac = ((o.scale - 0.5) / 2.5).clamp(0.0, 1.0) as f32;
        row.display = ss(format!("{:.0}%", o.scale * 100.0));
        let rots = [("none", tr("Normal")), ("left", tr("90° left")), ("right", tr("90° right")), ("inverted", "180°".to_string())];
        row.z1 = ModelRc::from(Rc::new(VecModel::from(
            rots.iter().map(|(v, label)| Choice { value: ss(*v), label: ss(label), ..Default::default() }).collect::<Vec<_>>(),
        )));
        row.rot = ss(o.rot_name());
        // picture settings: only what this screen is capable of
        let p = &o.picture;
        let flag = |v: Option<bool>| v.map(i32::from).unwrap_or(-1);
        row.hdr = flag(p.hdr);
        row.wcg = flag(p.wcg);
        row.sdr = -1.0;
        if let (Some(true), Some(v)) = (p.hdr, p.sdr_brightness) {
            row.sdr = ((v as f32 - 100.0) / 500.0).clamp(0.0, 1.0);
            row.sdr_text = ss(format!("{v} {}", tr("nits")));
        }
        row.bright = -1.0;
        if let (true, Some(v)) = (p.hdr != Some(false), p.brightness) {
            row.bright = v as f32 / 100.0;
            row.bright_text = ss(format!("{v}%"));
        }
        let choices = |list: &[(&str, String)]| {
            ModelRc::from(Rc::new(VecModel::from(
                list.iter().map(|(v, label)| Choice { value: ss(*v), label: ss(label), ..Default::default() }).collect::<Vec<_>>(),
            )))
        };
        row.vrr = ss(p.vrr.as_deref().unwrap_or(""));
        row.z2 = choices(&[("never", tr("Never")), ("automatic", tr("Automatic")), ("always", tr("Always"))]);
        row.rgb = ss(p.rgb_range.as_deref().unwrap_or(""));
        row.z3 = choices(&[("automatic", tr("Automatic")), ("full", tr("Full")), ("limited", tr("Limited"))]);
    }

    /// "hdr:on|off" | "wcg:on|off" | "sdr:FRAC" | "bright:FRAC" | "vrr:V" | "rgb:V" | "sel:NAME" | "move:NAME:X:Y" | enable | disable | primary | "res:WxH" | "rate:HZ" | "scale:FRAC" | "rot:R" | apply | revert
    fn display_op(&self, key: &str, op: &str) {
        let sel = self.disp_sel.borrow().clone();
        {
            let mut outs = self.disp.borrow_mut();
            let idx = outs.iter().position(|o| o.name == sel);
            let (cmd, arg) = op.split_once(':').unwrap_or((op, ""));
            match (cmd, idx) {
                ("sel", _) => *self.disp_sel.borrow_mut() = arg.to_string(),
                ("move", _) => {
                    let p: Vec<&str> = arg.rsplitn(3, ':').collect(); // y, x, name
                    if let (Some(name), Ok(x), Ok(y)) = (p.get(2), p.get(1).unwrap_or(&"").parse::<f64>(), p.first().unwrap_or(&"").parse::<f64>()) {
                        if let Some(i) = outs.iter().position(|o| &o.name == name) {
                            if outs[i].enabled {
                                displays::place(&mut outs, i, x as i32, y as i32);
                            }
                            *self.disp_sel.borrow_mut() = name.to_string();
                        }
                    }
                }
                ("enable" | "disable", Some(i)) => {
                    let on = cmd == "enable";
                    // never switch the last screen off
                    if on || outs.iter().filter(|o| o.enabled).count() > 1 {
                        outs[i].enabled = on;
                        if on {
                            let (x, y) = (outs.iter().filter(|o| o.enabled).map(|o| o.x + o.logical().0).max().unwrap_or(0), 0);
                            displays::place(&mut outs, i, x, y);
                        } else {
                            displays::normalize(&mut outs);
                            if outs[i].priority == 1 {
                                if let Some(j) = outs.iter().position(|o| o.enabled) {
                                    outs[j].priority = 1;
                                }
                                outs[i].priority = 0;
                            }
                        }
                    } else {
                        drop(outs);
                        self.say(tr("At least one screen stays on"));
                        return;
                    }
                }
                ("next", _) => {
                    if !outs.is_empty() {
                        let next = idx.map_or(0, |i| (i + 1) % outs.len());
                        *self.disp_sel.borrow_mut() = outs[next].name.clone();
                    }
                }
                ("side", Some(i)) => {
                    if outs[i].enabled {
                        displays::to_side(&mut outs, i, arg);
                    }
                }
                ("primary", Some(i)) => {
                    for (j, o) in outs.iter_mut().enumerate() {
                        o.priority = if j == i { 1 } else { 0 };
                    }
                }
                ("res", Some(i)) => {
                    if let Some((w, h)) = arg.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                        outs[i].set_mode(w, h, None);
                        let (x, y) = (outs[i].x, outs[i].y);
                        displays::place(&mut outs, i, x, y);
                    }
                }
                ("rate", Some(i)) => {
                    if let (Some(c), Ok(hz)) = (outs[i].cur().cloned(), arg.parse::<f64>()) {
                        outs[i].set_mode(c.w, c.h, Some(hz));
                    }
                }
                ("scale", Some(i)) => {
                    if let Ok(f) = arg.parse::<f64>() {
                        outs[i].scale = ((0.5 + f * 2.5) * 20.0).round() / 20.0; // 5 % steps
                        let (x, y) = (outs[i].x, outs[i].y);
                        displays::place(&mut outs, i, x, y);
                    }
                }
                ("rot", Some(i)) => {
                    outs[i].rot = displays::Out::rot_from(arg);
                    let (x, y) = (outs[i].x, outs[i].y);
                    displays::place(&mut outs, i, x, y);
                }
                ("hdr", Some(i)) => outs[i].picture.hdr = Some(arg == "on"),
                ("wcg", Some(i)) => outs[i].picture.wcg = Some(arg == "on"),
                ("sdr", Some(i)) => {
                    if let Ok(f) = arg.parse::<f64>() {
                        outs[i].picture.sdr_brightness = Some(((100.0 + f * 500.0) / 10.0).round() as u32 * 10);
                    }
                }
                ("bright", Some(i)) => {
                    if let Ok(f) = arg.parse::<f64>() {
                        // never black: the page to undo it would be on that screen
                        outs[i].picture.brightness = Some((f * 100.0).round().max(5.0) as u32);
                    }
                }
                ("vrr", Some(i)) => outs[i].picture.vrr = Some(arg.to_string()),
                ("rgb", Some(i)) => outs[i].picture.rgb_range = Some(arg.to_string()),
                ("revert", _) => *outs = self.disp_live.borrow().clone(),
                ("apply", _) => {
                    // what can leave a screen unreadable is tried first, and comes back by itself
                    let risky = displays::risky(&self.disp_live.borrow(), &outs);
                    let ok = if risky { displays::try_apply(&outs, TRIAL) } else { displays::apply(&outs) };
                    drop(outs);
                    // a VM's or remote console's absolute mouse must follow a rotation (kvarts-configd also
                    // notices it, a moment later)
                    std::thread::spawn(kvarts_config::input::map_absolute_pointers);
                    let live = displays::read();
                    *self.disp.borrow_mut() = live.clone();
                    *self.disp_live.borrow_mut() = live;
                    self.say(if ok { tr("Screens applied") } else { tr("Screens not applied") });
                    self.update_row(key);
                    if ok && risky {
                        *self.trial.borrow_mut() = Some((std::time::Instant::now() + std::time::Duration::from_secs(TRIAL.into()), key.to_string()));
                        self.trial_tick();
                    }
                    return;
                }
                _ => {}
            }
        }
        self.update_row(key);
    }

    fn image(&self, p: &kvarts_config::packages::Pic) -> Option<slint::Image> {
        use kvarts_config::packages::Pic;
        match p {
            Pic::File(path) => {
                if let Some(i) = self.images.borrow().get(path) {
                    return Some(i.clone());
                }
                let i = slint::Image::load_from_path(path).ok()?;
                let mut imgs = self.images.borrow_mut();
                if imgs.len() >= 96 {
                    imgs.clear();
                }
                imgs.insert(path.clone(), i.clone());
                Some(i)
            }
            Pic::Rgba { w, h, px } => {
                let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(*w, *h);
                buf.make_mut_bytes().copy_from_slice(px);
                Some(slint::Image::from_rgba8_premultiplied(buf))
            }
        }
    }

    fn card(&self, c: kvarts_config::packages::Card) -> Card {
        let lang = self.lang.borrow().clone();
        let pics: Vec<slint::Image> = c.pics.iter().filter_map(|p| self.image(p)).collect();
        let desc = if c.desc.is_empty() && !c.author.is_empty() { c.author.clone() } else { c.desc.clone() };
        let (perms, danger) = if c.has_manifest {
            (
                kvarts_config::manifest::permissions_summary(&c.permissions, &lang),
                kvarts_config::manifest::dangerous_warning(&c.permissions, &lang),
            )
        } else {
            (String::new(), String::new())
        };
        Card {
            value: ss(&c.id),
            label: ss(&c.name),
            desc: ss(desc),
            perms: ss(perms),
            danger: ss(danger),
            pics: ModelRc::from(Rc::new(VecModel::from(pics))),
            sw: ModelRc::from(Rc::new(VecModel::from(c.swatches.iter().map(|s| parse_color(s)).collect::<Vec<_>>()))),
            removable: c.removable,
            sample: c.sample.is_some(),
            cover: false,
        }
    }

    /// package kind of a gallery field
    fn pkg_kind(f: &Field) -> String {
        if f.kind == Kind::Gallery { "themes".into() } else { f.source.clone().unwrap_or_default() }
    }

    /// card buttons of a gallery: "op:del:ID", "op:play:ID", "op:install", "op:folder"
    fn pkg_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let kind = Self::pkg_kind(f);
        if let Some(id) = op.strip_prefix("del:") {
            let used = if kind == "rices" { kvarts_config::rice_switch::used_in(&self.store.borrow().dir, id) } else { vec![] };
            if !used.is_empty() {
                self.ask_drop_rice(id, &used);
                return;
            }
            match kvarts_config::packages::remove(&kind, id) {
                Ok(()) => {
                    if self.value(f).as_str() == Some(id) {
                        self.set_pending(key, self.default_for(f));
                    }
                    if kind == "themes" || kind == "rices" {
                        *self.themes.borrow_mut() = Themes::load();
                    }
                    if kind == "rices" || kvarts_config::packages::SHELL_KINDS.contains(&kind.as_str()) {
                        self.reload_registry();
                    }
                    self.say(format!("{} · {id}", tr("Removed")));
                    self.rebuild();
                }
                Err(e) => self.say(format!("{e}")),
            }
        } else if let Some(id) = op.strip_prefix("play:") {
            let sample = kvarts_config::packages::cards(&kind).into_iter().find(|c| c.id == id).and_then(|c| c.sample);
            if let Some(p) = sample {
                let p = p.display().to_string().replace('\'', "");
                kvarts_config::apply::run_cmd(&format!("pw-play '{p}' 2>/dev/null || paplay '{p}' 2>/dev/null || ffplay -nodisp -autoexit '{p}'"));
            }
        } else if op == "enable" {
            // the chosen package was switched off after failing: let it run again (configd sees the file change)
            let chosen = self.value(f).as_str().unwrap_or("").to_string();
            let slot = kvarts_config::slots::Slots::load().by_kind(&kind).map(|s| s.id.clone()).unwrap_or_default();
            match kvarts_config::disabled::enable(&slot, &chosen) {
                Ok(_) => {
                    self.say(format!("{} · {chosen}", tr("Enabled")));
                    self.rebuild();
                }
                Err(e) => self.say(format!("{e}")),
            }
        } else if op == "install" {
            self.browse(&format!("install:{kind}:{key}"), if kind == "wallpapers" { "image" } else { "archive" });
        } else if op == "installdir" {
            self.browse(&format!("install:{kind}:{key}"), "folder");
        } else if op == "folder" {
            open_folder(&kvarts_config::packages::user_dir(&kind));
        }
    }

    /// the Kvarts file chooser (`kvarts-filed`, files.sock). `target`: a text field key
    /// (the path goes into it) or "install:KIND:FIELD". `what`: file | image | archive | folder.
    fn browse(&self, target: &str, what: &str) {
        let tx = self.picked.clone();
        let (target, what) = (target.to_string(), what.to_string());
        let title = kvarts_dialog::title(&what);
        let start = match self.reg().field(&target).map(|f| self.value(f)).and_then(|v| v.as_str().map(std::path::PathBuf::from)) {
            Some(p) if p.is_dir() => p,
            Some(p) if p.parent().is_some_and(|d| d.is_dir()) => p.parent().unwrap().to_path_buf(),
            _ => downloads(),
        };
        std::thread::spawn(move || {
            let res = kvarts_dialog::choose_outcome(&what, &title, &start);
            let _ = tx.send((target, res));
        });
    }

    /// a file chooser answered
    fn picked(&self, target: &str, outcome: kvarts_dialog::DialogOutcome) {
        let path = match outcome {
            kvarts_dialog::DialogOutcome::Accepted(mut paths) => match paths.pop() {
                Some(p) => p.display().to_string(),
                None => return,
            },
            kvarts_dialog::DialogOutcome::Canceled => return,
            kvarts_dialog::DialogOutcome::Unavailable => {
                self.say(tr("The desktop shell is not running: type the path"));
                return;
            }
        };
        if let Some((kind, key)) = target.strip_prefix("install:").and_then(|r| r.split_once(':')) {
            *self.fp.borrow_mut() = (kind.to_string(), key.to_string());
            self.install(&path, false);
        } else {
            self.set_value(target, json!(path));
        }
    }

    /// the answer to "this package asks for …"
    fn consent(&self, yes: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_consent(ss(""));
            ui.set_consent_danger(ss(""));
        }
        if let Some(path) = self.asking.borrow_mut().take().filter(|_| yes) {
            if let Some(git_src) = path.strip_prefix("git:") {
                self.install_git(git_src, true);
            } else {
                self.install(&path, true);
            }
        }
    }

    fn install_git(&self, source: &str, accepted: bool) {
        let source = source.trim();
        if source.is_empty() {
            self.field_error("catalog.browse", tr("Enter a git URL first"));
            return;
        }
        let source = source.to_string();
        self.in_background(tr("Install"), move || {
            let res = kvarts_config::exchange::install_git(&source, None, accepted);
            Box::new(move |app| app.git_installed(&source, res))
        });
    }

    fn git_installed(&self, source: &str, res: anyhow::Result<kvarts_config::exchange::InstallReport>) {
        match res {
            Ok(r) => {
                if r.kind == "rices" {
                    *self.themes.borrow_mut() = Themes::load();
                }
                if r.kind == "rices" || kvarts_config::packages::SHELL_KINDS.contains(&r.kind.as_str()) {
                    self.reload_registry();
                }
                self.images.borrow_mut().clear();
                self.say(format!("{} · {}/{} {}", tr("Installed"), r.kind, r.id, r.version));
                self.rebuild();
            }
            Err(e) => match e.downcast_ref::<kvarts_config::packages::NeedsConsent>() {
                Some(asking) => {
                    let lang = self.lang.borrow().clone();
                    let text = kvarts_config::manifest::consent_text(&asking.0, &lang);
                    let danger = kvarts_config::manifest::consent_danger_text(&asking.0, &lang);
                    *self.asking.borrow_mut() = Some(format!("git:{source}"));
                    if let Some(ui) = self.ui.upgrade() {
                        ui.set_consent(ss(text));
                        ui.set_consent_danger(ss(danger));
                    }
                }
                None => self.say(format!("{}: {e:#}", tr("Install failed"))),
            },
        }
    }

    fn cached_ext_log(&self, id: &str, gpu: bool, problem: &str) -> String {
        if problem.is_empty() {
            return String::new();
        }
        if let Some((key, log)) = self.ext_logs.borrow().get(id) {
            if key == problem {
                return log.clone();
            }
        }
        let log = ext_journal_log(id, gpu);
        self.ext_logs.borrow_mut().insert(id.to_string(), (problem.to_string(), log.clone()));
        log
    }

    fn build_ext_items(&self, v: &Json) -> Vec<ExtItem> {
        let lang = self.lang.borrow().clone();
        let enabled_list = strings(v);
        let safe_mode = self.shown_value("extensions.safe_mode").and_then(|x| x.as_bool()).unwrap_or(false);
        let reg = self.reg();
        let ext_page = reg.pages.iter().find(|p| p.page.id == "extensions");
        let mut items: Vec<(String, ExtItem)> = kvarts_config::packages::list("extensions")
            .into_iter()
            .map(|(id, dir, builtin)| {
                let m = kvarts_config::manifest::Manifest::read(&dir).unwrap_or_default();
                let name = {
                    let n = m.name.get(&lang);
                    if n.is_empty() { id.clone() } else { n }
                };
                let desc = m.description.as_ref().map(|d| d.get(&lang)).unwrap_or_default();
                let mut meta_parts: Vec<String> = vec![];
                if !m.version.is_empty() {
                    meta_parts.push(format!("v{}", m.version));
                }
                if !m.author.is_empty() {
                    meta_parts.push(m.author.clone());
                }
                if m.gpu {
                    meta_parts.push("GPU".into());
                }
                let perms = kvarts_config::manifest::permissions_summary(&m.permissions, &lang);
                let danger = kvarts_config::manifest::dangerous_warning(&m.permissions, &lang);
                let dis_reason = kvarts_config::disabled::get("extension", &id);
                let static_problem = m.problem("extensions").map(|p| p.text(&lang)).or_else(|| {
                    if !dir.join("Main.qml").is_file() {
                        Some(tr("has no Main.qml"))
                    } else {
                        kvarts_config::manifest::forbidden_qml(&dir).into_iter().next().map(|(f, line, what)| {
                            format!("{}:{line}: {what}", f.file_name().unwrap_or_default().to_string_lossy())
                        })
                    }
                });
                let problem = dis_reason.clone().or(static_problem).unwrap_or_default();
                let enabled = enabled_list.iter().any(|x| x == &id);
                let active = !safe_mode && enabled && problem.is_empty();
                let has_settings = ext_page.is_some_and(|p| p.sections.iter().any(|s| s.owner.as_deref() == Some(id.as_str())));
                let log = self.cached_ext_log(&id, m.gpu, &problem);
                (
                    name.to_lowercase(),
                    ExtItem {
                        id: ss(&id),
                        name: ss(&name),
                        desc: ss(&desc),
                        meta: ss(meta_parts.join(" · ")),
                        perms: ss(&perms),
                        danger: ss(&danger),
                        enabled,
                        active,
                        disabled: dis_reason.is_some(),
                        problem: ss(&problem),
                        has_settings,
                        removable: !builtin,
                        log: ss(&log),
                    },
                )
            })
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items.into_iter().map(|(_, it)| it).collect()
    }

    /// operations from `ExtensionsCtl`: "on:ID", "off:ID", "open:ID", "enable:ID", "del:ID", "install", "installdir", "folder"
    fn ext_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if let Some(id) = op.strip_prefix("on:") {
            let mut list = strings(&self.value(f));
            if !list.iter().any(|x| x == id) {
                list.push(id.to_string());
            }
            // warn immediately in the status bar when enabling an extension that declares dangerous permissions
            if let Some(dir) = kvarts_config::packages::find("extensions", id) {
                if let Some(m) = kvarts_config::manifest::Manifest::read(&dir) {
                    let warn = kvarts_config::manifest::dangerous_warning(&m.permissions, &self.lang.borrow());
                    if !warn.is_empty() {
                        self.say(warn);
                    }
                }
            }
            self.set_value(key, json!(list));
            self.rebuild();
        } else if let Some(id) = op.strip_prefix("off:") {
            let mut list = strings(&self.value(f));
            list.retain(|x| x != id);
            self.set_value(key, json!(list));
            self.rebuild();
        } else if let Some(id) = op.strip_prefix("open:") {
            *self.ext_detail.borrow_mut() = id.to_string();
            self.rebuild();
        } else if let Some(id) = op.strip_prefix("enable:") {
            self.ext_logs.borrow_mut().remove(id);
            match kvarts_config::disabled::enable("extension", id) {
                Ok(_) => {
                    self.say(format!("{} · {id}", tr("Enabled")));
                    self.rebuild();
                }
                Err(e) => self.say(format!("{e}")),
            }
        } else if let Some(id) = op.strip_prefix("del:") {
            self.ext_logs.borrow_mut().remove(id);
            match kvarts_config::packages::remove("extensions", id) {
                Ok(()) => {
                    let mut list = strings(&self.value(f));
                    let before = list.len();
                    list.retain(|x| x != id);
                    if list.len() != before {
                        self.set_pending(key, json!(list));
                    }
                    let _ = kvarts_config::disabled::enable("extension", id);
                    if self.ext_detail.borrow().as_str() == id {
                        self.ext_detail.borrow_mut().clear();
                    }
                    self.reload_registry();
                    self.say(format!("{} · {id}", tr("Removed")));
                    self.rebuild();
                }
                Err(e) => self.say(format!("{e}")),
            }
        } else if op == "install" {
            self.browse(&format!("install:extensions:{key}"), "archive");
        } else if op == "installdir" {
            self.browse(&format!("install:extensions:{key}"), "folder");
        } else if op == "folder" {
            open_folder(&kvarts_config::packages::user_dir("extensions"));
        }
    }

    fn install(&self, path: &str, accepted: bool) {
        let (kind, key) = self.fp.borrow().clone();
        match kvarts_config::packages::install(&kind, std::path::Path::new(path), accepted) {
            Ok(ids) => {
                if kind == "themes" || kind == "rices" {
                    *self.themes.borrow_mut() = Themes::load();
                }
                if kind == "rices" || kvarts_config::packages::SHELL_KINDS.contains(&kind.as_str()) {
                    self.reload_registry();
                }
                self.images.borrow_mut().clear();
                if kind == "extensions" {
                    let reg = self.reg();
                    if let Some(f) = reg.field(&key) {
                        let mut list = strings(&self.value(f));
                        for id in &ids {
                            if !list.iter().any(|x| x == id) {
                                list.push(id.clone());
                            }
                        }
                        self.set_pending(&key, json!(list));
                    }
                } else if let Some(id) = ids.first() {
                    // pick what was just installed (the user can switch back before saving)
                    self.set_pending(&key, json!(id));
                }
                self.say(format!("{} · {}", tr("Installed"), ids.join(", ")));
                self.rebuild();
            }
            Err(e) => match e.downcast_ref::<kvarts_config::packages::NeedsConsent>() {
                Some(asking) => {
                    let lang = self.lang.borrow().clone();
                    let text = kvarts_config::manifest::consent_text(&asking.0, &lang);
                    let danger = kvarts_config::manifest::consent_danger_text(&asking.0, &lang);
                    *self.asking.borrow_mut() = Some(path.to_string());
                    if let Some(ui) = self.ui.upgrade() {
                        ui.set_consent(ss(text));
                        ui.set_consent_danger(ss(danger));
                    }
                }
                None => self.say(format!("{}: {e:#}", tr("Install failed"))),
            },
        }
    }

    fn visible(&self, f: &Field) -> bool {
        // light or dark is a choice only where the theme has both
        let one_look = f.key == "theme.mode" && { let t = self.themes.borrow(); t.light_of(&t.picked(&|k| self.lookup(k))).is_none() };
        !one_look && (self.scope.borrow().is_empty() || f.per_monitor())
    }

    /// the key an edit of `key` is kept under in `pending`
    fn pkey(&self, key: &str) -> String {
        if let Some(p) = self.reg().field(key).and_then(|f| f.live.as_deref()).filter(|p| *p != "device") {
            if let Some(id) = self.with_mouse(|m| m.id.clone()) {
                return mouse_key(&id, p);
            }
        }
        self.on_monitor(key).map(|m| mon_key(&m, key)).unwrap_or_else(|| key.to_string())
    }

    /// keep `v` as an unsaved edit of `key` (in the edited monitor's layer when there is one),
    /// or drop the edit when `v` is what is stored anyway
    fn stage(&self, key: &str, v: Json) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if let Some(p) = f.live.as_deref() {
            self.live_stage(p, v);
            return;
        }
        if let Some(m) = self.on_monitor(key) {
            let pk = mon_key(&m, key);
            let stored = self.store.borrow().get_monitor(&reg, &m, key);
            let everywhere = self.value_everywhere(f);
            let mut p = self.pending.borrow_mut();
            if stored.as_ref().is_some_and(|s| same_value(s, &v)) {
                p.remove(&pk);
            } else if same_value(&v, &everywhere) {
                // back to the profile's value: forget the monitor's own
                if stored.is_some() { p.insert(pk, Json::Null); } else { p.remove(&pk); }
            } else {
                p.insert(pk, v);
            }
            return;
        }
        if v == self.committed(f) { self.pending.borrow_mut().remove(key); } else { self.pending.borrow_mut().insert(key.into(), v); }
    }

    /// "All monitors" + every connected monitor, when the page has settings that may differ per monitor
    fn scope_choices(&self) -> Vec<Choice> {
        let id = self.page.borrow().clone();
        let has = self.query.borrow().trim().is_empty()
            && self.reg().pages.iter().find(|p| p.page.id == id).is_some_and(|p| p.sections.iter().any(|s| s.field.iter().any(|f| f.per_monitor())));
        let mons = self.monitors.borrow();
        if !has || mons.is_empty() {
            return vec![];
        }
        let mut v = vec![Choice { value: ss(""), label: ss(tr("All monitors")), ..Default::default() }];
        v.extend(mons.iter().map(|m| {
            Choice { value: ss(&m.id), label: ss(self.monitor_name(&m.id)), ..Default::default() }
        }));
        v
    }

    fn pick_scope(&self, id: &str) {
        *self.scope.borrow_mut() = id.to_string();
        self.rebuild();
    }

    // ---- profiles ---------------------------------------------------------------------------
    fn refresh_profiles(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let st = self.store.borrow();
        let list = kvarts_config::store::profiles(&st.dir);
        ui.set_profiles(ModelRc::from(Rc::new(VecModel::from(
            list.iter().map(|p| Choice { value: ss(p), label: ss(p), ..Default::default() }).collect::<Vec<_>>(),
        ))));
        ui.set_profile(ss(&st.profile));
    }

    /// `use:<name>`, `new:<name>` (a copy of the active one), `del` (the active one; asks twice)
    fn profile_op(&self, op: &str) {
        let dir = self.store.borrow().dir.clone();
        let active = self.store.borrow().profile.clone();
        self.profile_error("");
        if !self.pending.borrow().is_empty() {
            self.refresh_profiles();
            self.profile_error(&tr("Save or revert your changes first"));
            return;
        }
        let done = if let Some(name) = op.strip_prefix("use:") {
            if name == active { return; }
            kvarts_config::store::switch_profile(&dir, name, None).map(|_| tr("Profile") + ": " + name)
        } else if let Some(name) = op.strip_prefix("new:") {
            let name = name.trim();
            if !kvarts_config::store::valid_profile(name) {
                self.profile_error(&tr("A profile name is letters, digits, spaces, - and _"));
                return;
            }
            if kvarts_config::store::profiles(&dir).iter().any(|p| p == name) {
                self.profile_error(&tr("This profile already exists"));
                return;
            }
            kvarts_config::store::switch_profile(&dir, name, Some(&active)).map(|_| tr("New profile") + ": " + name)
        } else if op == "del" {
            if active == kvarts_config::store::DEFAULT_PROFILE {
                self.say(tr("The default profile stays"));
                return;
            }
            let title = fill(&tr("Delete the profile “{name}”?"), &[("name", &active)]);
            self.ask(Question::DropProfile(active), title, tr("Its settings are removed for good."), tr("Delete"), tr("Cancel"));
            return;
        } else {
            return;
        };
        self.profile_done(done);
    }

    fn profile_done(&self, done: anyhow::Result<String>) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_choosing(false);
        }
        match done {
            Ok(m) => {
                self.reload_store();
                *self.message.borrow_mut() = m;
                self.refresh_profiles();
                self.rebuild();
            }
            Err(e) => {
                self.refresh_profiles();
                self.say(format!("{}: {e}", tr("Save failed")));
            }
        }
    }

    /// an error stands under the name field, with the list open
    fn profile_error(&self, message: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        if !message.is_empty() {
            ui.set_choosing(true);
        }
        ui.set_profile_error(ss(message));
    }

    /// put a question over the window; its answer comes to `answer`
    fn ask(&self, q: Question, title: String, text: String, yes: String, no: String) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.set_ask_extra(ss(match q {
            Question::Close => tr("Don't save"),
            Question::GoBack => tr("Go back with old settings"),
            _ => String::new(),
        }));
        ui.set_ask_calm(matches!(q, Question::Close | Question::GoBack));
        ui.set_ask_title(ss(title));
        ui.set_ask_text(ss(text));
        ui.set_ask_yes(ss(yes));
        ui.set_ask_no(ss(no));
        *self.question.borrow_mut() = Some(q);
    }

    /// 1 = yes, 0 = no, 2 = the third way
    fn answer(&self, n: i32) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.set_ask_title(ss(""));
        let Some(q) = self.question.borrow_mut().take() else { return };
        match (q, n) {
            (Question::Close, 1) => {
                self.save();
                // what could not be saved keeps the window open, with the reason in the status line
                if self.pending.borrow().is_empty() {
                    let _ = ui.hide();
                }
            }
            (Question::Close, 2) => {
                self.revert();
                let _ = ui.hide();
            }
            (Question::ForgetWifi(ssid), 1) => self.net.forget_wifi(&ssid),
            (Question::ForgetBt(address), 1) => self.net.forget_bt(&address),
            (Question::GoBack, 1 | 2) => self.updates.go_back(n == 2),
            (Question::DropProfile(name), 1) => {
                let dir = self.store.borrow().dir.clone();
                let done = kvarts_config::store::switch_profile(&dir, kvarts_config::store::DEFAULT_PROFILE, None)
                    .and_then(|_| kvarts_config::store::delete_profile(&dir, &name))
                    .map(|_| format!("{} «{name}»", tr("Profile deleted")));
                self.profile_done(done);
            }
            (Question::DropRice(id), 1) => match kvarts_config::packages::remove("rices", &id) {
                Ok(()) => {
                    *self.themes.borrow_mut() = Themes::load();
                    self.say(format!("{} · {id}", tr("Removed")));
                    self.rebuild();
                }
                Err(e) => self.say(format!("{e}")),
            },
            _ => {}
        }
    }

    /// removing a rice somebody uses: say where, and what comes in its place
    fn ask_drop_rice(&self, id: &str, used: &[(String, String)]) {
        let many = kvarts_config::store::profiles(&self.store.borrow().dir).len() > 1;
        let mut places: Vec<String> = used
            .iter()
            .map(|(profile, key)| {
                let what = if key == "rice.name" { tr("the whole rice") } else { self.own_title(key) };
                if many { format!("{profile}: {what}") } else { what }
            })
            .collect();
        places.dedup();
        let text = format!("{}\n{}", fill(&tr("In use: {list}."), &[("list", &places.join(", "))]), tr("The standard look takes its place."));
        self.ask(Question::DropRice(id.into()), fill(&tr("Remove the rice “{name}”?"), &[("name", &id)]), text, tr("Remove"), tr("Cancel"));
    }

    /// the name of a setting for a question that stands apart from its page; `key` may carry a monitor
    fn own_title(&self, key: &str) -> String {
        let (monitor, key) = kvarts_config::store::split_monitor_key(key).map(|(m, k)| (Some(m), k)).unwrap_or((None, key));
        let title = self.reg().field(key).map(|f| f.title.get(&self.lang.borrow())).filter(|t| !t.is_empty()).unwrap_or_else(|| key.to_string());
        monitor.map(|m| format!("{title} · {m}")).unwrap_or(title)
    }

    /// a value as its own page would name it
    fn own_value(&self, key: &str, v: &Json) -> String {
        let key = kvarts_config::store::split_monitor_key(key).map(|(_, k)| k).unwrap_or(key);
        let reg = self.reg();
        let f = reg.field(key);
        match v {
            Json::Bool(on) => tr(if *on { "On" } else { "Off" }),
            Json::Number(n) => format!("{n} {}", f.and_then(|f| f.unit.clone()).unwrap_or_default()).trim().to_string(),
            Json::String(s) => {
                let lang = self.lang.borrow().clone();
                let choice = f.and_then(|f| f.choices.iter().find(|c| c.value == *s)).map(|c| c.label.get(&lang));
                let package = || f.and_then(|f| f.source.clone()).and_then(|src| kvarts_config::packages::cards(&src).into_iter().find(|c| c.id == *s)).map(|c| c.name);
                choice.or_else(package).filter(|n| !n.is_empty()).unwrap_or_else(|| if s.is_empty() {
                    tr("as in the theme")
                } else if s.starts_with('/') {
                    // a picture or a sound: its name says it, the folder only takes the room
                    s.rsplit('/').next().unwrap_or(s).to_string()
                } else {
                    s.clone()
                })
            }
            Json::Null => tr("as in the rice"),
            _ => tr("your own"),
        }
    }

    /// Another rice is about to be saved and settings of the user cover it: ask which to keep. False: nothing to ask.
    fn ask_own(&self, rice: &str) -> bool {
        let pending: Vec<String> = self.pending.borrow().keys().cloned().collect();
        let own = kvarts_config::rice_switch::covering(&self.store.borrow(), &self.reg(), &self.themes.borrow(), rice);
        let mut rows: Vec<OwnRow> = vec![];
        let mut by_hand: Vec<String> = vec![];
        // what was changed in this very window is meant for the new rice
        for o in own.into_iter().filter(|o| !pending.contains(&o.key)) {
            if o.theirs.is_null() {
                by_hand.push(o.key);
                continue;
            }
            // the user's own picture stays unless they say otherwise
            let on = o.field() != "wallpaper.path";
            let item = OwnItem { title: ss(self.own_title(&o.key)), mine: ss(self.own_value(&o.key, &o.mine)), theirs: ss(self.own_value(&o.key, &o.theirs)), on };
            rows.push(OwnRow { keys: vec![o.key], item });
        }
        if !by_hand.is_empty() {
            let mine = fill(&tr("changed by hand: {n}"), &[("n", &by_hand.len().to_string())]);
            let item = OwnItem { title: ss(tr("Colours, shape and fonts")), mine: ss(mine), theirs: ss(tr("as in the rice")), on: true };
            rows.insert(0, OwnRow { keys: by_hand, item });
        }
        let any = !rows.is_empty();
        *self.own.borrow_mut() = rows;
        self.show_own();
        any
    }

    fn show_own(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let items: Vec<OwnItem> = self.own.borrow().iter().map(|r| r.item.clone()).collect();
            ui.set_own(ModelRc::from(Rc::new(VecModel::from(items))));
        }
    }

    fn own_toggled(&self, i: i32, on: bool) {
        if let Some(r) = usize::try_from(i).ok().and_then(|i| self.own.borrow_mut().get_mut(i).map(|r| { r.item.on = on; r.item.clone() })) {
            if let Some(ui) = self.ui.upgrade() {
                ui.get_own().set_row_data(i as usize, r);
            }
        }
    }

    fn own_answer(&self, n: i32) {
        let rows = std::mem::take(&mut *self.own.borrow_mut());
        self.show_own();
        let take = match n {
            1 => vec![],
            2 => rows.into_iter().filter(|r| r.item.on).flat_map(|r| r.keys).collect(),
            _ => return,
        };
        self.save_with(&take);
    }

    /// Ctrl+W and the window's close button: true when the window may go now
    fn may_close(&self) -> bool {
        if self.pending.borrow().is_empty() {
            return true;
        }
        self.ask(Question::Close, tr("Save your changes?"), tr("They are lost if you close without saving."), tr("Save"), tr("Cancel"));
        false
    }

    /// the seconds left of a screen trial on its button; at the end the old layout is back
    fn trial_tick(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let Some(end) = self.trial.borrow().as_ref().map(|t| t.0) else { return };
        let left = end.saturating_duration_since(std::time::Instant::now()).as_secs_f64().ceil() as i32;
        if left > 0 {
            ui.set_trial(left);
        } else {
            self.trial_answer(false);
        }
    }

    fn trial_answer(&self, keep: bool) {
        let Some((_, key)) = self.trial.borrow_mut().take() else { return };
        if let Some(ui) = self.ui.upgrade() {
            ui.set_trial(0);
        }
        // kvarts-wmd answers once the screens are as they will stay
        let ok = displays::keep(keep);
        if !keep {
            std::thread::spawn(kvarts_config::input::map_absolute_pointers);
        }
        let live = displays::read();
        *self.disp.borrow_mut() = live.clone();
        *self.disp_live.borrow_mut() = live;
        self.say(if keep && ok { tr("Screens applied") } else { tr("The screens are as before") });
        self.update_row(&key);
    }

    /// is a section or field shown: its package is chosen and its `when` holds
    fn section_shown(&self, s: &kvarts_config::Section) -> bool {
        s.shown(&|k| self.shown_value(k))
    }

    fn field_shown(&self, f: &Field) -> bool {
        (self.battery || !(f.key.starts_with("power.battery.") || f.key.starts_with("power.lid_") || f.key == "weather.battery")) && !matches!(f.kind, Kind::Data | Kind::Header | Kind::App | Kind::Icon) && (f.kind != Kind::List || picks(f)) && self.visible(f) && f.state.as_deref().is_none_or(|s| !matches!(s, "keyboard.backlight" | "power.profile" | "power.charge_limit" | "sound.profile") || self.state_value(s).is_some()) && f.live.as_deref().is_none_or(|p| p == "device" || self.with_mouse(|m| m.supports(p)) == Some(true)) && f.when.as_ref().is_none_or(|w| w.holds(&|k| self.shown_value(k)))
    }

    /// the value the user has picked on this page, not only what is saved
    fn shown_value(&self, key: &str) -> Option<Json> {
        self.lookup(key).or_else(|| self.reg().field(key).map(|f| self.default_for(f)))
    }

    /// does a field answer the search? `Some(true)` when it is bound to exactly the asked keys. Text is every
    /// word, in any order, of the title (translated or English), the description, the key or a custom command.
    fn search_hit(&self, f: &Field, q: &str, keys: Option<&KeyQuery>) -> Option<bool> {
        let bound = matches!(f.kind, Kind::Shortcut | Kind::Commands);
        // only these: the value of a list field may have to ask a program, and this runs for every field on every key
        let value = bound.then(|| self.value(f));
        let entries: Vec<String> = match value.as_ref().and_then(|v| v.as_array()) {
            Some(a) => a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(),
            _ => vec![],
        };
        if let Some(k) = keys {
            let found = entries.iter().filter_map(|e| k.matches(e.split('\t').next().unwrap_or_default())).max();
            if found.is_some() || k.only_keys {
                return found;
            }
        }
        let lang = self.lang.borrow();
        let commands: Vec<&str> = entries.iter().filter_map(|e| e.split_once('\t').map(|(_, c)| c)).collect();
        let hay = format!("{} {} {} {} {}", f.title.get(&lang), f.title.get("en"), f.desc.as_ref().map(|d| d.get(&lang)).unwrap_or_default(), f.key, commands.join(" "))
            .to_lowercase()
            .replace('ё', "е");
        q.replace('ё', "е").split_whitespace().all(|w| hay.contains(w)).then_some(false)
    }

    /// pages that answer the search by their own words, also the live ones (Wi-Fi, Bluetooth, screens)
    fn found_pages(&self, q: &str) -> Vec<(String, String)> {
        let lang = self.lang.borrow().clone();
        let norm = |s: &str| s.to_lowercase().replace('ё', "е");
        let q = norm(q);
        if q.is_empty() || KeyQuery::parse(&q).is_some_and(|k| k.only_keys) {
            return vec![];
        }
        self.reg()
            .pages
            .iter()
            .filter(|p| {
                let mut hay: Vec<String> = vec![p.page.title.get(&lang), p.page.title.get("en"), page_words(&p.page.id)];
                if let Some(t) = &p.page.subtitle {
                    hay.extend([t.get(&lang), t.get("en")]);
                }
                for s in p.sections.iter().filter(|s| self.section_shown(s)) {
                    hay.extend([s.title.get(&lang), s.title.get("en")]);
                }
                let hay = norm(&hay.join(" "));
                q.split_whitespace().all(|w| hay.contains(w))
            })
            .map(|p| (p.page.id.clone(), p.page.title.get(&lang)))
            .collect()
    }

    /// what the main area shows
    fn page_sections(&self) -> (String, String, Vec<Shown>) {
        let (title, subtitle, mut secs) = self.all_sections();
        if self.only_changed.get() {
            for s in secs.iter_mut() {
                s.fields.retain(|f| self.differs(f));
                // what is asked for must be in sight
                s.fold = None;
            }
            secs.retain(|s| !s.fields.is_empty());
        }
        (title, subtitle, secs)
    }

    /// sections, settings and changed settings of the page (or of what the search found)
    fn counts(&self) -> (usize, usize, usize) {
        let secs = self.all_sections().2;
        let settings = || secs.iter().flat_map(|s| s.fields.iter()).filter(|f| !matches!(f.kind, Kind::Action | Kind::Info));
        (secs.len(), settings().count(), settings().filter(|f| self.differs(f)).count())
    }

    fn all_sections(&self) -> (String, String, Vec<Shown>) {
        let reg = self.reg();
        let q = self.query.borrow().trim().to_lowercase();
        if !q.is_empty() {
            let keys = KeyQuery::parse(&q);
            // (no exact key hit, section): sections with exactly the asked keys come first
            let mut out = vec![];
            for p in &reg.pages {
                for s in p.sections.iter().filter(|s| self.section_shown(s)) {
                    let mut hits: Vec<(bool, &Field)> = s
                        .field
                        .iter()
                        .filter(|f| self.field_shown(f))
                        .filter_map(|f| self.search_hit(f, &q, keys.as_ref()).map(|exact| (!exact, f)))
                        .collect();
                    hits.sort_by_key(|h| h.0);
                    if let Some(&(rank, _)) = hits.first() {
                        let fields: Vec<Field> = hits.into_iter().map(|h| h.1.clone()).collect();
                        let lang = self.lang.borrow();
                        let sec_title = if let Some(eid) = &s.owner {
                            let ext_name = kvarts_config::packages::find("extensions", eid)
                                .and_then(|d| kvarts_config::manifest::Manifest::read(&d))
                                .map(|m| m.name.get(&lang))
                                .filter(|n| !n.is_empty())
                                .unwrap_or_else(|| eid.clone());
                            format!("{} · {} · {}", p.page.title.get(&lang), ext_name, s.title.get(&lang))
                        } else {
                            format!("{} · {}", p.page.title.get(&lang), s.title.get(&lang))
                        };
                        out.push((rank, Shown { id: String::new(), layout: String::new(), preview: String::new(), title: sec_title, fields, fold: None }));
                    }
                }
            }
            out.sort_by_key(|s| s.0);
            return (tr("Search"), format!("«{}»", self.query.borrow().trim()), out.into_iter().map(|s| s.1).collect());
        }
        let id = self.page.borrow().clone();
        let Some(p) = reg.pages.iter().find(|p| p.page.id == id) else { return (String::new(), String::new(), vec![]) };
        let detail_id = if id == "extensions" { self.ext_detail.borrow().clone() } else { String::new() };
        let secs = p
            .sections
            .iter()
            .filter(|s| {
                if !detail_id.is_empty() {
                    s.owner.as_deref() == Some(detail_id.as_str())
                } else {
                    s.owner.is_none()
                }
            })
            .filter(|s| self.section_shown(s))
            .map(|s| Shown {
                id: s.id.clone(),
                layout: s.layout.clone().unwrap_or_default(),
                preview: s.preview.clone().unwrap_or_default(),
                title: s.title.get(&self.lang.borrow()),
                fields: s.also.iter().filter_map(|k| reg.field(k)).chain(&s.field).filter(|f| self.field_shown(f)).cloned().collect(),
                fold: s.collapsed.map(|closed| {
                    let key = format!("{id}/{}", s.id);
                    let flipped = self.flipped.borrow().contains(&key);
                    (key, closed == flipped)
                }),
            })
            .filter(|s| !s.fields.is_empty())
            .collect();
        if !detail_id.is_empty() {
            let lang = self.lang.borrow().clone();
            let dir = kvarts_config::packages::find("extensions", &detail_id);
            let m = dir.as_deref().and_then(kvarts_config::manifest::Manifest::read).unwrap_or_default();
            let title = {
                let n = m.name.get(&lang);
                if n.is_empty() { detail_id.clone() } else { n }
            };
            let sub = m.description.as_ref().map(|d| d.get(&lang)).unwrap_or_default();
            return (title, sub, secs);
        }
        (p.page.title.get(&self.lang.borrow()), p.page.subtitle.as_ref().map(|t| t.get(&self.lang.borrow())).unwrap_or_default(), secs)
    }

    fn rebuild(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let reg = self.reg();
        let scopes = self.scope_choices();
        if !scopes.iter().any(|c| c.value.as_str() == self.scope.borrow().as_str()) {
            self.scope.borrow_mut().clear();
        }
        ui.set_scope(ss(self.scope.borrow().as_str()));
        ui.set_scopes(ModelRc::from(Rc::new(VecModel::from(scopes))));
        if self.only_changed.get() && self.counts().2 == 0 {
            self.only_changed.set(false);
        }
        let filtered = self.only_changed.get();
        ui.set_only_changed(filtered);
        let (title, subtitle, secs) = self.page_sections();
        self.watch.set(secs.iter().flat_map(|s| s.fields.iter().filter_map(Self::gallery_kind)).collect());
        let searching = !self.query.borrow().trim().is_empty();
        let pages = self.found_pages(self.query.borrow().trim());
        ui.set_nothing_found(searching && secs.is_empty() && pages.is_empty());
        ui.set_found_pages(ModelRc::from(Rc::new(VecModel::from(pages.into_iter().map(|(v, l)| Choice { value: ss(v), label: ss(l), ..Default::default() }).collect::<Vec<_>>()))));
        let id = self.page.borrow().clone();
        let page = reg.pages.iter().find(|p| p.page.id == id).map(|p| &p.page);
        // the bust: the page's own, else its group's
        let hero = page.and_then(|p| p.hero.clone().or_else(|| reg.groups.iter().find(|g| g.id == p.group).and_then(|g| g.hero.clone())));
        let hero = if searching { String::new() } else { hero.unwrap_or_default() };
        let credit = page_art::hero_name(&hero);
        ui.set_hero_name(ss(if credit.is_empty() { String::new() } else { tr(credit) }));
        ui.set_page_hero(ss(hero));
        ui.set_page_icon(ss(if searching { "find" } else { page.map(page_icon).unwrap_or_default() }));
        ui.set_page_tint(ss(page.filter(|_| !searching).and_then(|p| p.tint.as_deref()).unwrap_or_default()));
        ui.set_page_word(ss(page.map(|p| page_art::page_word(&p.id, &p.group)).unwrap_or_default()));
        // the About, Wi-Fi, Bluetooth and Updates pages are drawn as live views of their own
        // their live view stands for the sections of only `info` fields; other sections (the proxy) follow it
        let is_about = id == "about" && !searching;
        let is_wifi = id == "wifi" && !searching && !filtered;
        let is_bt = id == "bluetooth" && !searching && !filtered;
        let is_upd = id == "updates" && !searching && !filtered;
        let live = is_wifi || is_bt || is_upd;
        let ext_id = if id == "extensions" && !searching { self.ext_detail.borrow().clone() } else { String::new() };
        if !ext_id.is_empty() {
            let lang = self.lang.borrow().clone();
            let dir = kvarts_config::packages::find("extensions", &ext_id);
            let m = dir.as_deref().and_then(kvarts_config::manifest::Manifest::read).unwrap_or_default();
            let mut meta_parts: Vec<String> = vec![];
            if !m.version.is_empty() { meta_parts.push(format!("v{}", m.version)); }
            if !m.author.is_empty() { meta_parts.push(m.author.clone()); }
            if m.gpu { meta_parts.push("GPU".into()); }
            let perms = kvarts_config::manifest::permissions_summary(&m.permissions, &lang);
            let danger = kvarts_config::manifest::dangerous_warning(&m.permissions, &lang);
            let dis = kvarts_config::disabled::get("extension", &ext_id);
            let err = dis.clone().or_else(|| m.problem("extensions").map(|p| p.text(&lang))).unwrap_or_default();
            let log = self.cached_ext_log(&ext_id, m.gpu, &err);
            ui.set_ext_back_label(ss(format!("← {}", tr("Extensions"))));
            ui.set_ext_detail_meta(ss(meta_parts.join(" · ")));
            ui.set_ext_detail_perms(ss(perms));
            ui.set_ext_detail_danger(ss(danger));
            ui.set_ext_detail_error(ss(err));
            ui.set_ext_detail_disabled(dis.is_some());
            ui.set_ext_detail_log(ss(log));
        } else {
            ui.set_ext_back_label(ss(""));
            ui.set_ext_detail_meta(ss(""));
            ui.set_ext_detail_perms(ss(""));
            ui.set_ext_detail_danger(ss(""));
            ui.set_ext_detail_error(ss(""));
            ui.set_ext_detail_disabled(false);
            ui.set_ext_detail_log(ss(""));
        }
        ui.set_about_page(is_about);
        ui.set_wifi_page(is_wifi);
        ui.set_bt_page(is_bt);
        ui.set_upd_page(is_upd);
        self.updates.set_page(is_upd);
        self.net.set_page(&id, searching);
        if is_about {
            let lang = self.lang.borrow().clone();
            let fields: Vec<&Field> = page_def_fields(reg.pages.iter().find(|p| p.page.id == "about"));
            let item = |key: &str| AboutItem {
                label: ss(fields.iter().find(|f| f.key == key).map(|f| f.title.get(&lang)).unwrap_or_default()),
                value: ss(about::value(key)),
            };
            let keys = ["about.os", "about.kvarts", "about.kwin", "about.kernel", "about.host", "about.model", "about.cpu", "about.gpu", "about.uptime", "about.disks"];
            ui.set_about_items(ModelRc::from(Rc::new(VecModel::from(keys.iter().map(|k| item(k)).collect::<Vec<_>>()))));
            let ((mu, mt), (du, dt)) = about::usage();
            let frac = |u: u64, t: u64| if t == 0 { 0.0 } else { (u as f64 / t as f64) as f32 };
            let stat = |key: &str, used: u64, total: u64| AboutStat {
                label: item(key).label,
                big: ss(about::gib_text(total)),
                sub: ss(fill(&tr("{used} used"), &[("used", &about::gib_text(used))])),
                frac: frac(used, total),
            };
            ui.set_about_stats(ModelRc::from(Rc::new(VecModel::from(vec![
                stat("about.memory", mu, mt),
                stat("about.disk", du, dt),
                AboutStat { label: item("about.uptime").label, big: item("about.uptime").value, sub: item("about.host").value, frac: -1.0 },
            ]))));
        }
        ui.set_page_title(ss(title));
        let subtitle = if self.scope.borrow().is_empty() { subtitle } else { tr("Only what can differ between monitors is shown. What you do not change here follows “All monitors”.") };
        ui.set_page_subtitle(ss(subtitle));
        let mut index = HashMap::new();
        // one column, in the order of the manifest: every row of every page then lines up on the same edges
        let mut shown: Vec<Section> = vec![];
        let drawn_live = |fields: &[Field]| (is_about || live) && fields.iter().all(|f| f.kind == Kind::Info);
        let total = secs.iter().filter(|s| !drawn_live(&s.fields)).count();
        // (title, target) of every section for the tree: its place in `shown`, or -1, -2… for a part of a live view
        let mut spots: Vec<(String, String, i32)> = vec![];
        let mut parts = 0;
        for Shown { id: sid, title: st, layout, preview, fields, fold, .. } in &secs {
            if drawn_live(fields) {
                parts -= 1;
                spots.push((sid.clone(), st.clone(), parts));
                continue;
            }
            spots.push((sid.clone(), st.clone(), shown.len() as i32));
            let (fold, open) = fold.clone().unwrap_or((String::new(), true));
            let fields: &[Field] = if open { fields } else { &[] };
            let rows: Vec<Row> = fields.iter().map(|f| self.make_row(f)).collect();
            let model = Rc::new(VecModel::from(rows));
            for (ri, f) in fields.iter().enumerate() {
                index.insert(f.key.clone(), (model.clone(), ri));
            }
            let number = if total > 1 { format!("{:02} / {total:02}", shown.len() + 1) } else { String::new() };
            shown.push(Section { number: ss(number), title: ss(st), rows: ModelRc::from(model), fold: ss(fold), open, layout: ss(layout), preview: ss(preview) });
        }
        ui.set_top(ModelRc::from(Rc::new(VecModel::from(shown))));
        *self.index.borrow_mut() = index;
        ui.set_current_page(ss(id.as_str()));
        let start = self.start_section.take();
        if let Some(s) = spots.iter().find(|s| s.0 == start && !start.is_empty()) {
            // the sections get their places when the window is drawn
            let (ui, spot) = (ui.as_weak(), s.2);
            slint::Timer::single_shot(std::time::Duration::from_millis(150), move || {
                if let Some(ui) = ui.upgrade() {
                    ui.invoke_go_to(spot);
                }
            });
        }
        if searching || is_about || spots.len() < 2 {
            spots.clear();
        }
        *self.spots.borrow_mut() = spots.into_iter().map(|s| (s.1, s.2)).collect();
        self.apply_pal();
        self.refresh_tree();
        self.refresh_status();
    }

    /// say what is wrong where it is wrong
    fn field_error(&self, key: &str, message: String) {
        self.errors.borrow_mut().insert(key.to_string(), message);
        self.update_row(key);
    }

    fn field_ok(&self, key: &str) {
        if self.errors.borrow_mut().remove(key).is_some() {
            self.update_row(key);
        }
    }

    fn update_row(&self, key: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if let Some((model, i)) = self.index.borrow().get(key) {
            model.set_row_data(*i, self.make_row(f));
        }
    }

    fn shown_color(&self, f: &Field) -> String {
        match (self.value(f).as_str(), &f.inherit) {
            (Some(""), Some(tok)) | (None, Some(tok)) => self.resolved().color(tok).to_string(),
            (Some(s), _) => s.to_string(),
            _ => "#ff00ff".into(),
        }
    }

    /// the kind of package a field's row lists, if it lists any
    fn gallery_kind(f: &Field) -> Option<String> {
        match f.kind {
            Kind::Gallery | Kind::Packages => Some(Self::pkg_kind(f)),
            Kind::Parts => Some("panel-parts".into()),
            Kind::Extensions => Some("extensions".into()),
            _ => None,
        }
    }

    /// packages came or went in a watched folder: reload package settings manifests if a code package changed,
    /// otherwise redraw only the affected gallery rows so the page stays put
    fn packages_changed(&self, c: watch::Changed) {
        if c.kinds.contains("themes") || c.kinds.contains("rices") {
            *self.themes.borrow_mut() = Themes::load();
        }
        // a preview picture may have been replaced under the same path
        self.images.borrow_mut().retain(|p, _| !c.paths.iter().any(|changed| p.starts_with(changed)));
        if c.kinds.iter().any(|k| k == "rices" || kvarts_config::packages::SHELL_KINDS.contains(&k.as_str())) {
            self.reload_registry();
            self.rebuild();
            return;
        }
        let reg = self.reg();
        let keys: Vec<String> = self
            .index
            .borrow()
            .keys()
            .filter(|k| reg.field(k).and_then(Self::gallery_kind).is_some_and(|kind| c.kinds.contains(&kind)))
            .cloned()
            .collect();
        for k in keys {
            self.update_row(&k);
        }
        if c.kinds.contains("themes") || c.kinds.contains("rices") {
            self.apply_pal();
        }
    }

    /// every change of `pending` ends here
    fn refresh_status(&self) {
        self.sync_preview();
        let Some(ui) = self.ui.upgrade() else { return };
        let (sections, settings, changed) = self.counts();
        ui.set_n_sections(ss(format!("{sections:02}")));
        ui.set_n_settings(ss(if settings == 0 { String::new() } else { format!("{settings:02}") }));
        ui.set_n_changed(ss(format!("{changed:02}")));
        let n = self.pending.borrow().len();
        ui.set_dirty(n > 0);
        let msg = if n > 0 {
            format!("{} · {n}", tr("Unsaved changes"))
        } else {
            self.message.borrow().clone()
        };
        ui.set_quiet(n == 0 && msg == tr("All saved"));
        ui.set_passing(n > 0 || ["Saved · live on your desktop", "Changes discarded"].iter().any(|m| tr(m) == msg));
        ui.set_status(ss(msg));
    }

    fn say(&self, m: String) {
        *self.message.borrow_mut() = m;
        self.refresh_status();
    }

    /// paint the app itself with the previewed theme
    fn apply_pal(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let theme = self.resolved();
        let style = self.themes.borrow().style_with(&|k| self.kept(k), &theme);
        let list = ui.global::<Style>().get_nav_list();
        kvarts_ui::apply_look!(ui, theme, style, |k: &str| self.shown_value(k));
        if ui.global::<Style>().get_nav_list() != list {
            self.refresh_tree();
        }
    }

    /// groups that have pages, in the order of the sidebar: (id, title, page defs)
    fn groups<'a>(&self, reg: &'a Registry) -> Vec<(String, String, Vec<&'a kvarts_config::Page>)> {
        let mut ids: Vec<&str> = reg.groups.iter().map(|g| g.id.as_str()).collect();
        for p in &reg.pages {
            if !ids.contains(&p.page.group.as_str()) {
                ids.push(&p.page.group);
            }
        }
        ids.into_iter()
            .map(|gid| {
                let title = reg.groups.iter().find(|g| g.id == gid).map(|g| g.title.get(&self.lang.borrow())).unwrap_or_else(|| gid.to_string());
                (gid.to_string(), title, reg.pages.iter().map(|p| &p.page).filter(|p| p.group == gid).collect::<Vec<_>>())
            })
            .filter(|g| !g.2.is_empty())
            .collect()
    }

    /// the sidebar tree and the path in the strip
    fn refresh_tree(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let reg = self.reg();
        let lang = self.lang.borrow().clone();
        let current = self.page.borrow().clone();
        let searching = !self.query.borrow().trim().is_empty();
        let open = self.open_groups.borrow().clone();
        let sections = self.spots.borrow();
        let total = reg.pages.len();
        // a flat list has every page of every group in it, and neither groups nor sections
        let flat = ui.global::<Style>().get_nav_list();
        let mut n = 0;
        let mut items = vec![];
        for (gi, (gid, gtitle, pages)) in self.groups(&reg).into_iter().enumerate() {
            let here = pages.iter().any(|p| p.id == current);
            let is_open = open.contains(&gid);
            items.push(TreeItem {
                id: ss(&gid),
                numeral: ss(roman(gi + 1)),
                title: ss(&gtitle),
                word: ss(page_art::group_word(&gid)),
                count: ss(pages.len().to_string()),
                open: is_open,
                here,
                shown: !flat,
                ..Default::default()
            });
            let shown = pages.iter().filter(|p| is_open || p.id == current).count();
            let mut row = 0;
            for (pi, p) in pages.iter().enumerate() {
                let here = p.id == current;
                if here {
                    let title = p.title.get(&lang);
                    if searching {
                        ui.set_path(ss(""));
                        ui.set_leaf(ss(tr("Search")));
                        ui.set_place(ss(""));
                    } else {
                        ui.set_path(ss(format!("{}.{}  {gtitle} /", roman(gi + 1), pi + 1)));
                        ui.set_leaf(ss(&title));
                        ui.set_place(ss(format!("{:02}/{total:02}", n + pi + 1)));
                    }
                }
                let seen = is_open || here || flat;
                row += usize::from(seen);
                let last = if seen { row == shown } else { pi + 1 == pages.len() };
                items.push(TreeItem { kind: 1, id: ss(&p.id), title: ss(p.title.get(&lang)), numeral: ss(format!("{}.{}", roman(gi + 1), pi + 1)), here: here && !searching, first: pi == 0 && gi > 0, last, shown: seen, icon: ss(page_icon(p)), tint: ss(p.tint.as_deref().unwrap_or_default()), ..Default::default() });
                if here && !flat {
                    for (si, (title, spot)) in sections.iter().enumerate() {
                        items.push(TreeItem { kind: 2, id: ss(&p.id), shown: true, title: ss(title), spot: *spot, first: si == 0, last: si + 1 == sections.len(), trunk: !last, ..Default::default() });
                    }
                }
            }
            n += pages.len();
        }
        if sync_tree(&self.tree, items) {
            let tree = Rc::downgrade(&self.tree);
            let folded = ui.global::<Motion>().get_change().max(0) as u64 + 40;
            slint::Timer::single_shot(std::time::Duration::from_millis(folded), move || {
                let Some(tree) = tree.upgrade() else { return };
                for i in (0..tree.row_count()).rev() {
                    if tree.row_data(i).is_some_and(|r| r.kind == 2 && !r.shown) {
                        tree.remove(i);
                    }
                }
            });
        }
    }

    /// open the group of the current page
    fn open_own_group(&self) {
        let page = self.page.borrow().clone();
        if let Some(p) = self.reg().pages.iter().find(|p| p.page.id == page) {
            self.open_groups.borrow_mut().insert(p.page.group.clone());
        }
    }

    // ---- edits ------------------------------------------------------------------------------
    /// what is stored right now for this field (the "clean" state pending edits are compared to)
    fn committed(&self, f: &Field) -> Json {
        self.store.borrow().get(&f.key).unwrap_or_else(|| {
            if is_theme_override(&f.key) && matches!(f.kind, Kind::Color | Kind::Text | Kind::Font) { json!("") } else { self.default_for(f) }
        })
    }

    fn set_value(&self, key: &str, val: Json) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if f.state.is_some() && !matches!(f.state.as_deref(), Some("time.set" | "about.host")) {
            self.state_set(f, val);
            return;
        }
        if f.transient {
            self.transient.borrow_mut().insert(key.to_string(), val.clone());
            self.run_apply(f, &val);
            self.update_row(key);
            return;
        }
        self.stage(key, val);
        self.fit_day(key);
        if key == "locale.lang" {
            self.sync_lang();
        }
        if key == "theme.name" || key == "locale.lang" || key == "extensions.safe_mode" || reg.is_condition(key) || f.live.as_deref() == Some("device") || reg.field(key).is_some_and(|f| matches!(f.kind, Kind::Packages)) {
            // swatches/base values of every row change; a package's sections come and go with its pick
            self.rebuild();
        } else {
            self.update_row(key);
            if key.starts_with("anim.") {
                self.apply_pal();
            }
            if key.starts_with("theme.") {
                self.apply_pal();
                self.refresh_color_rows();
            }
            self.refresh_status();
        }
    }

    /// the snow page's dates: a day the chosen month does not have cannot be picked (31 April becomes 30)
    fn fit_day(&self, key: &str) {
        let Some((end, "month" | "day")) = key.strip_prefix("weather.").and_then(|k| k.split_once('_')) else { return };
        let reg = self.reg();
        let at = |part: &str| reg.field(&format!("weather.{end}_{part}")).map(|f| self.value(f));
        let (Some(month), Some(day)) = (at("month"), at("day")) else { return };
        let last = month_days(month.as_str().and_then(|m| m.parse().ok()).unwrap_or(1));
        if day.as_f64().is_some_and(|d| d > f64::from(last)) {
            let key = format!("weather.{end}_day");
            self.stage(&key, json!(f64::from(last)));
            self.update_row(&key);
        }
    }

    /// base colours changed (other row edited): keep swatches in step
    fn refresh_color_rows(&self) {
        let keys: Vec<String> = self.index.borrow().keys().filter(|k| k.starts_with("theme.colors.")).cloned().collect();
        for k in keys {
            self.update_row(&k);
        }
    }

    fn set_text(&self, key: &str, t: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if f.transient {
            self.transient.borrow_mut().insert(key.to_string(), json!(t));
            self.field_ok(key);
            return; // no row refresh while typing (keeps the caret)
        }
        if f.kind == Kind::Color && !t.is_empty() && !kvarts_config::theme::is_hex(t) {
            // a whole rgb(…)/hsl(…)/oklch(…) is turned into hex; anything else is not a colour (yet)
            if let Some(c) = color::parse(t).filter(|_| t.trim_end().ends_with(')')) {
                self.set_value(key, json!(color::hex(c)));
            }
            return;
        }
        self.field_ok(key);
        if is_theme_override(key) && f.kind == Kind::Color {
            self.set_value(key, json!(t));
        } else if is_theme_override(key) {
            // fonts: do not refresh the row while typing (keeps the caret), only preview
            self.stage(key, json!(t));
            self.apply_pal();
            self.refresh_status();
        } else {
            self.stage(key, json!(t));
            self.refresh_status();
        }
    }

    fn slide(&self, key: &str, frac: f64) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let (min, max, step) = (f.min.unwrap_or(0.0), f.max.unwrap_or(100.0), f.step.unwrap_or(1.0).max(0.0001));
        let v = (min + frac * (max - min)).clamp(min, max);
        let v = (((v - min) / step).round() * step + min).clamp(min, max);
        self.set_value(key, json!(v));
    }

    /// a switch of an `apps` list: "on:ID" or "off:ID"
    fn app_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        if f.state.as_deref() == Some("autostart") {
            self.autostart_op(f, op);
            return;
        }
        let Some((what, id)) = op.split_once(':') else { return };
        let mut off: Vec<String> = self.value(f).as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        off.retain(|x| x != id);
        if what == "off" {
            off.push(id.to_string());
        }
        self.set_value(key, json!(off));
    }

    /// edits of a `binds` list: "add", "del:I", "set:I:t|a:VALUE"
    /// what the items of a list row are picked from: (value, name)
    fn picked_from(&self, f: &Field) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = f.choices.iter().map(|c| (c.value.clone(), c.label.get(&self.lang.borrow()).to_string())).collect();
        all.extend(f.source.iter().flat_map(|s| self.source_list(s)));
        all
    }

    fn list_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let list = list_after(strings(&self.value(f)), op, f.max.map(|m| m as usize));
        self.set_value(key, json!(list));
    }

    fn bind_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let mut list: Vec<String> = self.value(f).as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        let parts: Vec<&str> = op.splitn(4, ':').collect();
        match parts.as_slice() {
            ["add"] => {
                let used: Vec<String> = list.iter().filter_map(|p| p.split_once('=').map(|(t, _)| t.to_string())).collect();
                let t = f.choices.iter().map(|c| c.value.clone()).find(|v| !used.contains(v)).or_else(|| f.choices.first().map(|c| c.value.clone())).unwrap_or_default();
                let a = f.actions.first().map(|c| c.value.clone()).unwrap_or_default();
                list.push(format!("{t}={a}"));
            }
            ["del", i] => { if let Ok(i) = i.parse::<usize>() { if i < list.len() { list.remove(i); } } }
            ["set", i, col, v] => {
                if let Ok(i) = i.parse::<usize>() {
                    if let Some((t, a)) = list.get(i).and_then(|p| p.split_once('=')).map(|(t, a)| (t.to_string(), a.to_string())) {
                        list[i] = if *col == "t" { format!("{v}={a}") } else { format!("{t}={v}") };
                    }
                }
            }
            _ => return,
        }
        self.set_value(key, json!(list));
    }

    fn btn_name(&self, c: &str) -> String {
        match c {
            "close" => trc("window button", "Close"),
            "minimize" => trc("window button", "Minimise"),
            "maximize" => trc("window button", "Maximise"),
            "pin" => trc("window button", "On all desktops"),
            "above" => trc("window button", "Keep above"),
            "below" => trc("window button", "Keep below"),
            "shade" => trc("window button", "Shade"),
            "help" => trc("window button", "Help"),
            "menu" => trc("window button", "Window menu"),
            "appmenu" => trc("window button", "App menu"),
            "spacer" => trc("window button", "Spacer"),
            _ => c.to_string(),
        }
    }

    /// drag and drop in the window-button editor: "drop|CODE|FROMZONE|FROMIDX|TOZONE|TOIDX" (zones l c r; p = palette, x = off)
    fn buttons_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let mut z = split_zones(self.value(f).as_str().unwrap_or("||"));
        let p: Vec<&str> = op.split('|').collect();
        let zi = |s: &str| match s { "l" => Some(0), "c" => Some(1), "r" => Some(2), _ => None };
        let [_, code, from, fidx, to, tidx] = p.as_slice() else { return };
        let mut tidx: usize = tidx.parse::<i64>().unwrap_or(0).max(0) as usize;
        if let (Some(fz), Ok(fi)) = (zi(from), fidx.parse::<usize>()) {
            if fi < z[fz].len() && z[fz][fi] == *code {
                z[fz].remove(fi);
                if zi(to) == Some(fz) && fi < tidx {
                    tidx -= 1;
                }
            }
        }
        if let Some(tz) = zi(to) {
            if *code != "spacer" {
                for zz in z.iter_mut() { zz.retain(|c| c != code); }
            }
            let i = tidx.min(z[tz].len());
            z[tz].insert(i, code.to_string());
        }
        self.set_value(key, json!(z.iter().map(|v| v.join(",")).collect::<Vec<_>>().join("|")));
    }

    fn parts_op(&self, key: &str, op: &str) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let mut list = split_parts(self.value(f).as_str().unwrap_or(""));
        edit_parts(&mut list, op);
        self.set_value(key, json!(list.join(",")));
    }

    fn step(&self, key: &str, dir: i32) {
        let reg = self.reg();
        let Some(f) = reg.field(key) else { return };
        let (min, max, step) = (f.min.unwrap_or(0.0), f.max.unwrap_or(100.0), f.step.unwrap_or(1.0));
        let cur = self.value(f).as_f64().unwrap_or(min);
        self.set_value(key, json!((cur + dir as f64 * step).clamp(min, max)));
    }

    fn reset_key(&self, key: &str) {
        let reg = self.reg();
        // the hint of a monitor's own value (in "All monitors" mode): forget that monitor's override
        if let Some((m, k)) = split_mon_key(key) {
            let pk = mon_key(m, k);
            if self.store.borrow().get_monitor(&reg, m, k).is_some() { self.pending.borrow_mut().insert(pk, Json::Null); } else { self.pending.borrow_mut().remove(&pk); }
            self.rebuild();
            return;
        }
        let Some(f) = reg.field(key) else { return };
        let blank = is_theme_override(key) && matches!(f.kind, Kind::Color | Kind::Text);
        let v = if self.on_monitor(key).is_some() { self.value_everywhere(f) } else if blank { json!("") } else { self.default_for(f) };
        self.stage(key, v);
        self.rebuild();
    }

    /// the language of the window follows the picked one at once (and the saved one when it is discarded)
    /// the window's fixed words, in the current language
    fn apply_strings(&self, ui: &MainWindow) {
        ui.set_t_brand_sub(ss(tr("Settings")));
        ui.set_t_search(ss(tr("Search settings…")));
        ui.set_t_save(ss(tr("Save")));
        ui.set_t_revert(ss(tr("Revert")));
        ui.set_t_files(ss(tr("Files")));
        ui.set_t_profile(ss(tr("Profile")));
        ui.set_t_sections(ss(trc("counter", "Sections")));
        ui.set_t_settings(ss(trc("counter", "Settings")));
        ui.set_t_changed(ss(trc("counter", "Changed")));
        ui.set_t_reset_page(ss(tr("Reset page")));
        ui.set_t_new_profile(ss(tr("Name of the new profile")));
        ui.set_t_trial_title(ss(tr("Keep these screen settings?")));
        ui.set_t_trial_text(ss(tr("If nothing is pressed, the old settings come back.")));
        ui.set_t_trial_keep(ss(tr("Keep")));
        ui.set_t_trial_back(ss(tr("Go back")));
        {
            let t = ui.global::<Tr>();
            t.set_install(ss(tr("Install from file…")));
            t.set_tip_reset(ss(tr("Back to the default")));
            t.set_tip_remove(ss(tr("Remove")));
            t.set_tip_up(ss(tr("Move up")));
            t.set_tip_down(ss(tr("Move down")));
            t.set_tip_dismiss(ss(tr("Dismiss")));
            t.set_tip_profile_del(ss(tr("Delete this profile")));
            t.set_tip_profile_new(ss(tr("Create the profile")));
            t.set_d_is_primary(ss(tr("Primary")));
            t.set_d_make_primary(ss(tr("Make primary")));
            t.set_d_note(ss(tr("Screens change with Apply, not with Save.")));
            t.set_net_note(ss(tr("Changes here work at once; there is nothing to save.")));
            t.set_search_none(ss(tr("Nothing found")));
            t.set_folder(ss(tr("Open folder")));
            t.set_sample_title(ss(tr("Title")));
            t.set_delete(ss(tr("Delete?")));
            t.set_play(ss(tr("Play")));
            t.set_details(ss(tr("Details")));
            t.set_fp_cancel(ss(tr("Cancel")));
            t.set_consent_title(ss(tr("This package asks for")));
            t.set_consent_note(ss(tr("Kvarts cannot lock a package in: install only what you trust.")));
            t.set_consent_ok(ss(tr("Allow and install")));
            t.set_own_title(ss(tr("Some settings are your own")));
            t.set_own_note(ss(tr("They cover what the rice brings. What you take from the rice is put away and comes back with the rice you leave now.")));
            t.set_own_keep(ss(tr("Keep mine")));
            t.set_own_take(ss(tr("Take from the rice")));
            t.set_d_enabled(ss(tr("Enabled")));
            t.set_d_primary(ss(tr("Primary")));
            t.set_d_primary_hint(ss(tr("The panel and new windows go here first")));
            t.set_d_res(ss(tr("Resolution")));
            t.set_d_rate(ss(tr("Refresh rate")));
            t.set_d_scale(ss(tr("Scale")));
            t.set_d_hdr(ss(tr("HDR")));
            t.set_d_hdr_hint(ss(tr("High dynamic range. The screen may blink while it switches.")));
            t.set_d_wcg(ss(tr("Wide color gamut")));
            t.set_d_sdr(ss(tr("SDR brightness")));
            t.set_d_sdr_hint(ss(tr("How bright ordinary content is while HDR is on.")));
            t.set_d_bright(ss(tr("Brightness")));
            t.set_d_vrr(ss(tr("Adaptive sync")));
            t.set_d_vrr_hint(ss(tr("The refresh rate follows the frame rate (VRR).")));
            t.set_d_rgb(ss(tr("RGB range")));
            t.set_d_rot(ss(tr("Orientation")));
            t.set_d_apply(ss(tr("Apply")));
            t.set_d_revert(ss(tr("Revert")));
            t.set_d_hint(ss(tr("Drag the screens to arrange them; they snap edge to edge. Click a screen to change it. With the keyboard: Space picks the next screen, arrows move it.")));
            t.set_d_none(ss(tr("No screens found")));
            t.set_install_dir(ss(tr("Install a folder…")));
            t.set_net_daemon_off(ss(tr("kvarts-netd is not running")));
            t.set_net_nm_off(ss(tr("NetworkManager is not running")));
            t.set_net_wifi(ss(tr("Wi-Fi")));
            t.set_net_airplane(ss(tr("Airplane mode")));
            t.set_net_hotspot(ss(tr("Hotspot")));
            t.set_net_rescan(ss(tr("Rescan")));
            t.set_net_scanning(ss(tr("Scanning…")));
            t.set_net_hidden(ss(tr("Hidden network")));
            t.set_net_connected(ss(tr("Connected")));
            t.set_net_available(ss(tr("Available")));
            t.set_net_saved_sec(ss(tr("Saved networks")));
            t.set_net_wifi_off(ss(tr("Wi-Fi is off")));
            t.set_net_looking(ss(tr("Looking for networks…")));
            t.set_net_connect(ss(tr("Connect")));
            t.set_net_disconnect(ss(tr("Disconnect")));
            t.set_net_forget(ss(tr("Forget")));
            t.set_net_saved(ss(tr("Saved")));
            t.set_net_password(ss(tr("Password")));
            t.set_net_ssid(ss(tr("Network name (SSID)")));
            t.set_net_show(ss(tr("Show")));
            t.set_net_hide(ss(tr("Hide")));
            t.set_net_close(ss(tr("Close")));
            t.set_net_ip(ss(tr("IP address")));
            t.set_net_gateway(ss(tr("Gateway")));
            t.set_net_dns(ss(tr("DNS")));
            t.set_net_mac(ss(tr("MAC address")));
            t.set_net_speed(ss(tr("Speed")));
            t.set_net_security(ss(tr("Security")));
            t.set_net_device(ss(tr("Device")));
            t.set_net_signal(ss(tr("Signal")));
            t.set_net_band(ss(tr("Band")));
            t.set_net_open(ss(tr("Open")));
            t.set_net_filter(ss(tr("Filter networks…")));
            t.set_bt_no_adapter(ss(tr("No Bluetooth adapter")));
            t.set_bt_off(ss(tr("Bluetooth is off")));
            t.set_bt_discoverable(ss(tr("Visible to others")));
            t.set_bt_search(ss(tr("Search devices")));
            t.set_bt_stop(ss(tr("Stop search")));
            t.set_bt_devices(ss(tr("Devices")));
            t.set_bt_looking(ss(tr("Looking for devices…")));
            t.set_bt_hint(ss(tr("Press Search to find nearby devices.")));
            t.set_bt_pair(ss(tr("Pair")));
            t.set_ext_none(ss(tr("No extensions installed yet.")));
            t.set_ext_running(ss(tr("Running")));
            t.set_ext_disabled(ss(tr("Disabled")));
            t.set_ext_broken(ss(tr("Won't run")));
            t.set_ext_configure(ss(tr("Settings")));
            t.set_ext_reenable(ss(tr("Enable again")));
            t.set_ext_logs(ss(tr("Logs")));
            t.set_danger_tag(ss(tr("⚠ Risk")));
        }
        self.net.refresh_lang();
    }

    /// configd rewrites its catalog when the language or a translation changes, also from outside this window
    fn follow_language(&self) {
        let stamp = catalog_stamp();
        if stamp == self.catalog_stamp.replace(stamp) || self.pending.borrow().contains_key("locale.lang") {
            return; // nothing new, or the language picked here and not yet saved wins
        }
        let file = kvarts_ipc::runtime_dir().join("i18n.json");
        let Some(lang) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Json>(&t).ok()).and_then(|j| j["lang"].as_str().map(str::to_owned)) else { return };
        if kvarts_config::i18n::current().lang != lang {
            kvarts_config::i18n::set_lang(&lang);
        } else if !kvarts_config::i18n::refresh() {
            return;
        }
        if self.pending.borrow().is_empty() {
            self.reload_store();
            *self.message.borrow_mut() = tr("All saved");
        }
        self.translate();
        self.rebuild();
    }

    fn reload_store(&self) {
        let st = self.store.borrow().reload();
        self.store_stamp.set(st.mtime());
        *self.store.borrow_mut() = st;
    }

    /// The shell changes settings too (widgets, the wallpaper, the profile). Edits not saved yet stay as they are.
    fn follow_store(&self) {
        if self.store.borrow().mtime() == self.store_stamp.get() {
            return;
        }
        self.reload_store();
        self.refresh_profiles();
        // with edits under way the page is not rebuilt under the user's hands
        if self.pending.borrow().is_empty() {
            self.rebuild();
        }
    }

    /// Work that waits for the network: the window stays alive, `f` gives what to do here with the result.
    fn in_background(&self, what: String, f: impl FnOnce() -> Finish + Send + 'static) {
        if self.busy.replace(true) {
            return; // the first press is still at work
        }
        self.say(format!("{what} …"));
        let tx = self.jobs.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }

    /// everything that keeps translated text, after the process language changed
    fn translate(&self) {
        *self.lang.borrow_mut() = kvarts_config::i18n::current().lang.clone();
        if let Some(ui) = self.ui.upgrade() {
            self.apply_strings(&ui);
        }
    }

    fn sync_lang(&self) {
        // only a language that was chosen: the field's default is not the language the session runs in
        let v = self.kept("locale.lang").and_then(|v| v.as_str().map(str::to_owned));
        kvarts_config::i18n::set_lang(&kvarts_config::i18n::ui_lang(v.as_deref()));
        self.translate();
    }

    fn save(&self) {
        // on top of what the files hold now, not of what they held when the window opened
        if self.store.borrow().mtime() != self.store_stamp.get() {
            self.reload_store();
            self.refresh_profiles();
        }
        let rice = self.pending.borrow().get("rice.name").and_then(|v| v.as_str().map(str::to_owned));
        if rice.is_some_and(|r| r != kvarts_config::rice_switch::chosen(&self.store.borrow()) && self.ask_own(&r)) {
            return;
        }
        self.save_with(&[]);
    }

    /// `take`: settings of the user that make way for the rice being put on
    fn save_with(&self, take: &[String]) {
        let reg = self.reg();
        let pending: Vec<(String, Json)> = self.pending.borrow().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        // equal to what the (new) theme or schema gives anyway: store nothing, so it keeps following the theme
        let defaults: HashMap<String, Json> = pending.iter().filter_map(|(k, _)| reg.field(k).map(|f| (k.clone(), self.default_for(f)))).collect();
        let mut refused = false;
        {
            let mut st = self.store.borrow_mut();
            let rice = pending.iter().find(|(k, _)| k == "rice.name").and_then(|(_, v)| v.as_str());
            if let Some(Err(e)) = rice.map(|r| kvarts_config::rice_switch::switch(&mut st, &reg, r, take)) {
                drop(st);
                self.say(format!("{}: {e:#}", tr("Save failed")));
                return;
            }
            for (k, v) in pending.iter().filter(|(k, _)| k != "rice.name") {
                if let Some((mouse, prop)) = split_mouse_key(k) {
                    refused |= !self.live_save(mouse, prop, v);
                    continue;
                }
                if let Some((m, key)) = split_mon_key(k) {
                    if v.is_null() {
                        st.remove_monitor(m, key);
                    } else if let Err(e) = st.set_monitor(&reg, m, key, v) {
                        eprintln!("kvarts-settings: {e}");
                    }
                    continue;
                }
                let Some(f) = reg.field(k) else { continue };
                let blank = Self::is_blank_override(f, v);
                if blank || (!is_theme_override(k) && defaults.get(k).is_some_and(|d| same_value(v, d))) {
                    st.remove(k);
                } else {
                    st.set(k, v);
                }
            }
            if let Err(e) = st.save() {
                drop(st);
                self.say(format!("{}: {e}", tr("Save failed")));
                return;
            }
            self.store_stamp.set(st.mtime());
            if let Some(r) = rice {
                kvarts_config::rice_switch::forget_kept(&st, r);
            }
        }
        self.pending.borrow_mut().clear();
        *self.message.borrow_mut() = if refused { tr("Mouse settings not applied") } else { tr("Saved · live on your desktop") };
        self.sync_lang();
        self.rebuild();
    }

    fn revert(&self) {
        // an open colour picker would bring the discarded colour back
        self.pick_drop();
        self.pending.borrow_mut().clear();
        *self.message.borrow_mut() = tr("Changes discarded");
        self.sync_lang();
        self.rebuild();
    }

    fn reset_page(&self) {
        let reg = self.reg();
        let (_, _, secs) = self.page_sections();
        // a reset also covers what is folded or hidden by a condition just now
        let id = self.page.borrow().clone();
        let detail_id = if id == "extensions" { self.ext_detail.borrow().clone() } else { String::new() };
        let keys: Vec<String> = if self.query.borrow().trim().is_empty() {
            reg.pages
                .iter()
                .filter(|p| p.page.id == id)
                .flat_map(|p| {
                    p.sections.iter().filter(|s| {
                        let owner_match = if !detail_id.is_empty() { s.owner.as_deref() == Some(detail_id.as_str()) } else { s.owner.is_none() };
                        owner_match && (s.gate.is_none() || self.section_shown(s))
                    })
                })
                .flat_map(|s| s.field.iter().filter(|f| self.visible(f)))
                .filter(|f| !matches!(f.kind, Kind::Action))
                .map(|f| f.key.clone())
                .collect()
        } else {
            secs.iter().flat_map(|s| s.fields.iter()).filter(|f| !matches!(f.kind, Kind::Action)).map(|f| f.key.clone()).collect()
        };
        for k in keys {
            let Some(f) = reg.field(&k) else { continue };
            let blank = is_theme_override(&k) && matches!(f.kind, Kind::Color | Kind::Text);
            let v = if self.on_monitor(&k).is_some() { self.value_everywhere(f) } else if blank { json!("") } else { self.default_for(f) };
            self.stage(&k, v);
        }
        self.rebuild();
    }

    fn clear_theme_overrides(&self) {
        let reg = self.reg();
        let keys: Vec<String> = reg.fields().filter(|f| is_theme_override(&f.key)).map(|f| f.key.clone()).collect();
        for k in keys {
            let Some(f) = reg.field(&k) else { continue };
            let v = if matches!(f.kind, Kind::Color | Kind::Text) { json!("") } else { self.default_for(f) };
            if v == self.committed(f) { self.pending.borrow_mut().remove(&k); } else { self.pending.borrow_mut().insert(k, v); }
        }
    }

    fn action(&self, key: &str) {
        let reg = self.reg();
        if reg.field(key).is_some_and(|f| self.state_action(f)) {
            return;
        }
        match key {
            "theme.action.reset" => {
                self.clear_theme_overrides();
                self.rebuild();
            }
            k if k.contains(".install_") => {
                let kind = k.rsplit(".install_").next().unwrap_or("").replace('_', "-");
                self.browse(&format!("install:{kind}:"), "archive");
            }
            k if reg.field(k).is_some_and(|f| f.kind == Kind::Text && f.browse.is_some()) => {
                let what = reg.field(k).and_then(|f| f.browse.clone()).unwrap_or_default();
                self.browse(k, &what);
            }
            k if reg.field(k).is_some_and(|f| f.kind == Kind::Font) => self.pick_show(k),
            "catalog.action.sync" => {
                let url = self.lookup("catalog.url").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                if url.trim().is_empty() {
                    self.field_error("catalog.url", tr("Enter a catalog git URL first"));
                    return;
                }
                self.in_background(tr("Sync catalog"), move || {
                    let res = kvarts_config::exchange::sync_catalog(url.trim());
                    Box::new(move |app| match res {
                        Ok(cat) => {
                            app.say(format!("{} · {} ({})", tr("Catalog synced"), cat.catalog.name, cat.packages.len()));
                            app.rebuild();
                        }
                        Err(e) => app.say(format!("{}: {e:#}", tr("Sync failed"))),
                    })
                });
            }
            "catalog.action.install_url" => {
                let url = self.lookup("catalog.git_url").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                self.install_git(&url, false);
            }
            "rice.action.rollback" => {
                let id = self.lookup("rice.name").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| "kvarts".into());
                if !kvarts_config::rice::has_previous(&id) {
                    self.say(tr("This rice has no previous version"));
                    return;
                }
                match kvarts_config::rice::rollback(&id) {
                    Ok(()) => {
                        *self.themes.borrow_mut() = Themes::load();
                        self.images.borrow_mut().clear();
                        self.say(format!("{} · {id}", tr("The previous version is back")));
                        self.rebuild();
                    }
                    Err(e) => self.say(format!("{e:#}")),
                }
            }
            "theme.action.open" => open_folder(&kvarts_config::theme::user_dir()),
            "rice.action.save" => self.save_rice(),
            "theme.action.export" => {
                let name = self.lookup("theme.export_name").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                if name.trim().is_empty() {
                    self.field_error("theme.export_name", tr("Name your theme first"));
                    return;
                }
                let res = self.resolved();
                // the whole look goes into the theme, not only colours: frame, panel, icons, animations…
                let carry: Vec<(String, Json)> = reg
                    .fields()
                    .filter(|f| ["wm.deco", "slot.", "look.", "shell.", "anim."].iter().any(|p| f.key.starts_with(p)))
                    .filter(|f| !f.transient && !matches!(f.kind, Kind::Action))
                    .map(|f| (f.key.clone(), self.value(f)))
                    .collect();
                let exported = self.themes.borrow().export(&res, &name, &carry);
                match exported {
                    Ok(id) => {
                        *self.themes.borrow_mut() = Themes::load();
                        self.clear_theme_overrides();
                        self.set_pending("theme.name", json!(id.clone()));
                        self.set_pending("theme.export_name", json!(""));
                        self.say(format!("{} · {id}", tr("Theme saved")));
                        self.rebuild();
                    }
                    Err(e) => self.say(format!("{e}")),
                }
            }
            _ => {
                if let Some(f) = reg.field(key) {
                    if let Some(t) = &f.apply {
                        let cmd = kvarts_config::apply::render(t, &Json::Null, &|k| self.lookup(k));
                        let tx = self.done.clone();
                        let title = f.title.get(&self.lang.borrow());
                        self.say(format!("{} …", title));
                        std::thread::spawn(move || {
                            let (ok, last) = kvarts_config::apply::run_wait(&cmd);
                            let _ = tx.send(format!("{}{}", if ok { "OK · " } else { "ERR · " }, last));
                        });
                    }
                }
            }
        }
    }

    /// "Save as a rice": the look as it is on the screen, what is not yet applied included
    fn save_rice(&self) {
        let name = self.lookup("rice.save_name").and_then(|v| v.as_str().map(str::trim).map(str::to_owned)).unwrap_or_default();
        if name.is_empty() {
            self.field_error("rice.save_name", tr("Name your rice first"));
            return;
        }
        let wallpaper = self.lookup("rice.save_wallpaper").and_then(|v| v.as_bool()).unwrap_or(false);
        let mut st = self.store.borrow().clone();
        for (k, v) in self.pending.borrow().iter().filter(|(k, _)| split_mon_key(k).is_none() && split_mouse_key(k).is_none()) {
            if v.is_null() {
                st.remove(k);
            } else {
                st.set(k, v);
            }
        }
        let id = kvarts_config::rice_make::id_of(&name);
        let saved = kvarts_config::rice_make::save(&id, &name, wallpaper, &self.reg(), &self.themes.borrow(), &st);
        match saved {
            Ok(saved) => {
                *self.themes.borrow_mut() = Themes::load();
                self.transient.borrow_mut().remove("rice.save_name");
                let said = std::iter::once(format!("{} · {id}", tr("Rice saved"))).chain(saved.left).collect::<Vec<_>>().join(" · ");
                self.rebuild();
                // its picture for the gallery; a rice without one is as good
                self.in_background(said.clone(), move || {
                    let _ = kvarts_config::rice_make::shoot(&id);
                    Box::new(move |app| {
                        app.say(said);
                        app.rebuild();
                    })
                });
            }
            Err(e) => self.field_error("rice.save_name", format!("{e:#}")),
        }
    }

    /// immediate effect of a transient field (never saved)
    fn run_apply(&self, f: &Field, v: &Json) {
        kvarts_config::apply::run(f, v, &|k| self.lookup(k));
    }

    fn set_pending(&self, key: &str, v: Json) {
        self.stage(key, v);
    }
}

/// Every colour token any theme defines but no manifest declares becomes a colour field automatically,
/// so a theme author can add a token and users can edit it with no UI/schema change.
fn add_palette_section(reg: &mut Registry, themes: &Themes) {
    use kvarts_config::{Section, Text};
    let known: Vec<String> = reg.fields().map(|f| f.key.clone()).collect();
    let fields: Vec<Field> = themes
        .all_color_tokens()
        .into_iter()
        .filter(|t| !known.contains(&format!("theme.colors.{t}")))
        .map(|t| Field {
            key: format!("theme.colors.{t}"),
            kind: Kind::Color,
            title: Text::Plain(t.replace('-', " · ")),
            desc: None,
            default: None,
            min: None,
            max: None,
            step: None,
            unit: None,
            choices: vec![],
            actions: vec![],
            inherit: None,
            item: None,
            alpha: false,
            palette: vec![],
            sources: vec![],
            was: None,
            browse: None,
            button: None,
            when: None,
            source: None,
            shortcut: None,
            apply: None,
            device: false,
            transient: false,
            live: None,
            state: None,
            scope: None,
        })
        .collect();
    if fields.is_empty() {
        return;
    }
    if let Some(p) = reg.pages.iter_mut().find(|p| p.page.id == "colors") {
        // Text is translated when shown; tr_noop marks it for kvarts-i18n
        p.sections.push(Section { id: "palette".into(), title: Text::Plain(tr_noop("Palette (all other colours)").into()), column: None, collapsed: Some(true), layout: Some("swatches".into()), field: fields, ..Default::default() });
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let mut reg = Registry::load();
    let themes0 = Themes::load();
    add_palette_section(&mut reg, &themes0);
    let store = Store::load();
    let store_stamp = store.mtime();
    shortcuts::add_system_sections(&mut reg, &|k| store.get(k).is_some());
    let lang = kvarts_config::i18n::ui_lang(store.get("locale.lang").as_ref().and_then(|v| v.as_str()));
    kvarts_config::i18n::set_lang(&lang);
    let ui = MainWindow::new()?;
    kvarts_ui::draw_glyphs!(ui);
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (jtx, jrx) = std::sync::mpsc::channel::<Finish>();
    let (ptx, prx) = std::sync::mpsc::channel::<(String, kvarts_dialog::DialogOutcome)>();
    let first = reg.pages.first().map(|p| p.page.id.clone()).unwrap_or_default();
    // an older page id (a merged page) still opens the page that has its settings now
    let last = last_page_file().and_then(|f| std::fs::read_to_string(f).ok()).filter(|_| std::env::args().nth(1).is_none());
    let (start, mut start_toc) = std::env::args()
        .nth(1)
        .or_else(|| last.map(|l| l.trim().to_string()))
        .and_then(|a| reg.resolve_page(&a))
        .unwrap_or((first, String::new()));
    let start_ext = if start == "extensions" && !start_toc.is_empty() {
        std::mem::take(&mut start_toc)
    } else {
        String::new()
    };
    let app = Rc::new(App {
        keys: Default::default(),
        reg: RefCell::new(Rc::new(reg)),
        themes: RefCell::new(themes0),
        lang: RefCell::new(lang),
        catalog_stamp: Cell::new(catalog_stamp()),
        watch: watch::Watch::start(),
        net: net::NetBridge::start(&ui),
        updates: updates::Updates::start(&ui),
        pick: Default::default(),
        states: Default::default(),
        preview: Default::default(),
        store: RefCell::new(store),
        pending: RefCell::new(HashMap::new()),
        transient: RefCell::new(HashMap::new()),
        done: tx,
        jobs: jtx,
        busy: Cell::new(false),
        sources: Default::default(),
        store_stamp: Cell::new(store_stamp),
        picked: ptx,
        page: RefCell::new(start),
        query: RefCell::new(String::new()),
        flipped: Default::default(),
        message: RefCell::new(String::new()),
        index: RefCell::new(HashMap::new()),
        ui: ui.as_weak(),
        images: RefCell::new(HashMap::new()),
        mice: RefCell::new(None),
        mouse_sel: RefCell::new(String::new()),
        disp: RefCell::new(vec![]),
        disp_live: RefCell::new(vec![]),
        disp_sel: RefCell::new(String::new()),
        scope: RefCell::new(String::new()),
        monitors: RefCell::new(kvarts_config::monitors::connected()),
        question: Default::default(),
        trial: Default::default(),
        errors: Default::default(),
        battery: has_battery(std::path::Path::new("/sys/class/power_supply")),
        start_section: RefCell::new(start_toc),
        open_groups: Default::default(),
        spots: Default::default(),
        tree: Default::default(),
        only_changed: Cell::new(false),
        ext_detail: RefCell::new(start_ext),
        ext_logs: RefCell::new(HashMap::new()),
        fp: RefCell::new(Default::default()),
        asking: Default::default(),
        own: Default::default(),
    });
    *app.message.borrow_mut() = tr("All saved");

    pick::wire(&app, &ui);
    app.apply_strings(&ui);
    app.refresh_profiles();
    ui.set_tree(ModelRc::from(app.tree.clone()));
    app.open_own_group();
    {
        let app = app.clone();
        ui.on_consent_answer(move |yes| app.consent(yes));
    }

    {
        let app = app.clone();
        ui.on_ext_back(move || {
            app.ext_detail.borrow_mut().clear();
            app.rebuild();
        });
    }
    {
        let app = app.clone();
        ui.on_ext_reenable(move || {
            let id = app.ext_detail.borrow().clone();
            if !id.is_empty() {
                match kvarts_config::disabled::enable("extension", &id) {
                    Ok(_) => {
                        app.say(format!("{} · {id}", tr("Enabled")));
                        app.rebuild();
                    }
                    Err(e) => app.say(format!("{e}")),
                }
            }
        });
    }
    {
        let app = app.clone();
        ui.on_select(move |id| {
            *app.page.borrow_mut() = id.to_string();
            app.ext_detail.borrow_mut().clear();
            if let Some(file) = last_page_file() {
                // forgetting the page is no reason to complain
                let _ = file.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(file, id.as_str());
            }
            app.errors.borrow_mut().clear();
            app.state_forget();
            app.query.borrow_mut().clear();
            app.only_changed.set(false);
            app.open_own_group();
            *app.mice.borrow_mut() = None;
            app.rebuild();
        });
    }
    {
        let app = app.clone();
        {
            let app = app.clone();
            ui.global::<Fold>().on_toggle(move |k| {
                let k = k.to_string();
                if !app.flipped.borrow_mut().remove(&k) {
                    app.flipped.borrow_mut().insert(k);
                }
                app.rebuild();
            });
        }
        {
            let app = app.clone();
            ui.on_open_group(move |id| {
                let shut = app.open_groups.borrow_mut().remove(id.as_str());
                if !shut {
                    app.open_groups.borrow_mut().insert(id.to_string());
                }
                app.refresh_tree();
            });
        }
        {
            let app = app.clone();
            ui.on_filter_changed(move || {
                app.only_changed.set(!app.only_changed.get());
                app.rebuild();
            });
        }
        ui.on_search(move |q| {
            *app.query.borrow_mut() = q.to_string();
            app.rebuild();
        });
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_toggled(move |k, v| app.set_value(&k, json!(v)));
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_picked(move |k, v| {
            match app.reg().field(&k).map(|f| f.kind) {
                Some(Kind::List) => app.list_op(&k, &v),
                Some(Kind::Binds) => app.bind_op(&k, &v),
                Some(Kind::Apps) => app.app_op(&k, &v),
                Some(Kind::Extensions) => app.ext_op(&k, &v),
                Some(Kind::Shortcut | Kind::Commands) => app.shortcut_op(&k, &v),
                Some(Kind::Buttons) => app.buttons_op(&k, &v),
                Some(Kind::Parts) => app.parts_op(&k, &v),
                Some(Kind::Packages) if k == "catalog.browse" && !v.starts_with("op:") => app.install_git(&v, false),
                Some(Kind::Packages | Kind::Gallery) if v.starts_with("op:") => app.pkg_op(&k, &v[3..]),
                Some(Kind::Displays) => app.display_op(&k, &v),
                _ => app.set_value(&k, json!(v.to_string())),
            }
        });
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_typed(move |k, t| app.set_text(&k, &t));
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_slid(move |k, f| app.slide(&k, f as f64));
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_stepped(move |k, d| app.step(&k, d));
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_reset(move |k| app.reset_key(&k));
    }
    {
        let app = app.clone();
        ui.global::<Edit>().on_action(move |k| app.action(&k));
    }
    {
        let app = app.clone();
        ui.on_save(move || app.save());
    }
    {
        let app = app.clone();
        ui.on_profile_op(move |op| app.profile_op(&op));
    }
    {
        let app = app.clone();
        ui.on_pick_scope(move |id| app.pick_scope(&id));
    }
    {
        let app = app.clone();
        ui.on_revert(move || app.revert());
    }
    {
        let app = app.clone();
        ui.on_own_toggled(move |i, on| app.own_toggled(i, on));
    }
    {
        let app = app.clone();
        ui.on_own_answer(move |n| app.own_answer(n));
    }
    {
        let app = app.clone();
        ui.on_ask_answer(move |n| app.answer(n));
    }
    {
        let app = app.clone();
        ui.on_trial_answer(move |keep| app.trial_answer(keep));
    }
    {
        let app = app.clone();
        ui.on_close_window(move || {
            if app.may_close() {
                if let Some(ui) = app.ui.upgrade() {
                    let _ = ui.hide();
                }
            }
        });
    }
    {
        let app = app.clone();
        ui.window().on_close_requested(move || if app.may_close() { slint::CloseRequestResponse::HideWindow } else { slint::CloseRequestResponse::KeepWindowShown });
    }
    {
        let app = app.clone();
        ui.global::<NetUi>().on_forget(move |ssid| {
            let title = fill(&tr("Forget the network “{name}”?"), &[("name", &ssid)]);
            app.ask(Question::ForgetWifi(ssid.to_string()), title, tr("Its password is removed; you will have to type it again."), tr("Forget"), tr("Cancel"));
        });
    }
    {
        let app = app.clone();
        ui.global::<UpdUi>().on_go_back(move |version| {
            let title = fill(&tr("Go back to Kvarts {version}?"), &[("version", &version)]);
            let text = tr("The panel disappears for a moment, your windows stay. You can keep the settings you have now, or bring back those from before the update.");
            app.ask(Question::GoBack, title, text, tr("Go back"), tr("Cancel"));
        });
    }
    {
        let app = app.clone();
        ui.global::<BtUi>().on_forget(move |address| {
            let title = fill(&tr("Forget the device “{name}”?"), &[("name", &app.net.bt_name(&address))]);
            app.ask(Question::ForgetBt(address.to_string()), title, tr("To use it again you will have to pair it anew."), tr("Forget"), tr("Cancel"));
        });
    }
    {
        let app = app.clone();
        ui.on_reset_page(move || app.reset_page());
    }
    ui.on_open_files(|| open_folder(&std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/kvarts")));
    app.rebuild();
    let timer = slint::Timer::default();
    {
        let app = app.clone();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(500), move || {
            app.follow_language();
            app.follow_store();
            app.net.tick();
            app.trial_tick();
            app.state_tick();
            while let Ok(c) = app.watch.changed.try_recv() {
                app.packages_changed(c);
            }
            while let Ok((t, outcome)) = prx.try_recv() {
                app.picked(&t, outcome);
            }
            while let Ok(finish) = jrx.try_recv() {
                app.busy.set(false);
                finish(&app);
            }
            let mut last = None;
            while let Ok(m) = rx.try_recv() {
                last = Some(m);
            }
            if let Some(m) = last {
                app.sources.borrow_mut().clear();
                app.state_forget(); // a change of the system came back
                app.rebuild(); // device lists may have changed
                app.say(m);
            }
        });
    }
    {
        let app = app.clone();
        ui.on_record_key(move |text, ctrl, alt, shift, meta, released| app.record_key(&text, ctrl, alt, shift, meta, released));
    }
    {
        let app = app.clone();
        ui.on_record_mouse(move |button, ctrl, alt, shift, meta| app.record_mouse(&button, ctrl, alt, shift, meta));
    }
    {
        let app = app.clone();
        ui.on_record_cancel(move || app.record_end());
    }
    app.watch_extra_keys(ui.window());
    let done = ui.run();
    app.record_end(); // never leave KWin with its shortcuts blocked
    done
}

#[cfg(test)]
mod helper_tests {
    use super::*;

    /// a list that is equal to its default is not written to the file; it must not be read back as one entry
    #[test]
    fn an_unset_list_shows_all_of_its_default() {
        let field = |kind: &str| serde_json::from_value::<Field>(json!({ "key": "k.v", "kind": kind, "label": "V", "source": "layouts" })).unwrap();
        let list: Vec<(String, String)> = [("us", "English (US)"), ("ru", "Русский")].map(|(v, l)| (v.into(), l.into())).into();
        assert_eq!(unset_from_source(&field("list"), json!(["us", "ru"]), &list), json!(["us", "ru"]));
        assert_eq!(unset_from_source(&field("choice"), json!("ru"), &list), json!("ru"));
        assert_eq!(unset_from_source(&field("choice"), json!("de"), &list), json!("us"));
    }

    #[test]
    fn times_hold_every_half_hour_and_the_one_set() {
        assert_eq!(times(None).len(), 48);
        let t = times(Some("21:45"));
        assert_eq!((t.len(), t[44].0.as_str()), (49, "21:45"));
        assert_eq!(times(Some("07:00")).len(), 48);
    }

    #[test]
    fn a_mouse_battery_is_not_the_machines() {
        let dir = std::env::temp_dir().join(format!("kvarts-power-{}", std::process::id()));
        let add = |name: &str, scope: &str| {
            let d = dir.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("type"), "Battery\n").unwrap();
            std::fs::write(d.join("scope"), scope).unwrap();
        };
        add("hid-mouse", "Device\n");
        assert!(!has_battery(&dir));
        add("BAT0", "");
        assert!(has_battery(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn monitor_keys_round_trip() {
        assert_eq!(mon_key("DP-1", "dock.margin"), "@DP-1/dock.margin");
        assert_eq!(split_mon_key("@DP-1/dock.margin"), Some(("DP-1", "dock.margin")));
        assert_eq!(split_mon_key(&mon_key("HDMI-A-1", "a.b.c")), Some(("HDMI-A-1", "a.b.c")));
    }

    #[test]
    fn plain_keys_are_not_monitor_keys() {
        assert_eq!(split_mon_key("dock.margin"), None);
        assert_eq!(split_mon_key("@nokey"), None);
        assert_eq!(split_mon_key(""), None);
        // only the first slash splits
        assert_eq!(split_mon_key("@M/a/b"), Some(("M", "a/b")));
    }

    #[test]
    fn a_month_has_no_more_days_than_it_has() {
        assert_eq!([1, 2, 4, 11, 12].map(super::month_days), [31, 29, 30, 30, 31]);
    }

    #[test]
    fn numbers_compare_regardless_of_int_or_float() {
        assert!(same_value(&json!(0), &json!(0.0)));
        assert!(same_value(&json!(8), &json!(8.0)));
        assert!(!same_value(&json!(8), &json!(8.5)));
        assert!(same_value(&json!("a"), &json!("a")));
        assert!(!same_value(&json!("1"), &json!(1)));
        assert!(!same_value(&json!(true), &json!(1)));
        assert!(same_value(&json!([1, 2]), &json!([1, 2])));
        assert!(!same_value(&json!(null), &json!(0)));
    }

    #[test]
    fn colors_parse_in_all_notations() {
        let c = |s: &str| parse_color(s);
        assert_eq!(c("#ff8000"), slint::Color::from_rgb_u8(255, 128, 0));
        assert_eq!(c("ff8000"), slint::Color::from_rgb_u8(255, 128, 0));
        assert_eq!(c("  #FF8000 "), slint::Color::from_rgb_u8(255, 128, 0));
        assert_eq!(c("#f80"), slint::Color::from_rgb_u8(0xff, 0x88, 0));
        assert_eq!(c("#11223344"), slint::Color::from_argb_u8(0x44, 0x11, 0x22, 0x33));
    }

    #[test]
    fn broken_colors_are_loud_magenta_not_a_panic() {
        let magenta = slint::Color::from_rgb_u8(255, 0, 255);
        assert_eq!(parse_color(""), magenta);
        assert_eq!(parse_color("#12345"), magenta);
        assert_eq!(parse_color("blue"), magenta);
        // right length, non-hex digits: reads as 0 per channel
        assert_eq!(parse_color("#zzzzzz"), slint::Color::from_rgb_u8(0, 0, 0));
    }

    #[test]
    fn numbers_are_shown_without_noise() {
        assert_eq!(fmt_num(0.0), "0");
        assert_eq!(fmt_num(12.0), "12");
        assert_eq!(fmt_num(-3.0), "-3");
        assert_eq!(fmt_num(1.5), "1.5");
        assert_eq!(fmt_num(0.25), "0.2");
        assert_eq!(fmt_num(2.04), "2.0");
    }

    #[test]
    fn roman_numerals() {
        assert_eq!(roman(0), "");
        for (n, r) in [(1, "I"), (4, "IV"), (9, "IX"), (14, "XIV"), (40, "XL"), (90, "XC"), (400, "CD"), (1994, "MCMXCIV"), (3999, "MMMCMXCIX")] {
            assert_eq!(roman(n), r);
        }
    }

    #[test]
    fn theme_overrides_are_recognised_by_prefix() {
        assert!(is_theme_override("theme.colors.accent"));
        assert!(is_theme_override("theme.fonts.ui"));
        assert!(is_theme_override("theme.shape.radius"));
        assert!(!is_theme_override("theme.name"));
        assert!(!is_theme_override("dock.theme.colors.x"));
        assert!(!is_theme_override(""));
    }

    #[test]
    fn button_layout_zones_split_on_bars() {
        let z = split_zones("menu,pin|  |close, maximize");
        assert_eq!(z[0], vec!["menu", "pin"]);
        assert!(z[1].is_empty());
        assert_eq!(z[2], vec!["close", "maximize"]);
        let z = split_zones("");
        assert!(z.iter().all(|p| p.is_empty()));
        let z = split_zones("a");
        assert_eq!(z[0], vec!["a"]);
        assert!(z[1].is_empty() && z[2].is_empty());
        // a fourth zone is dropped
        let z = split_zones("a|b|c|d");
        assert_eq!((z[0].len(), z[1].len(), z[2].len()), (1, 1, 1));
        assert_eq!(z[2], vec!["c"]);
    }

    #[test]
    fn every_button_kind_has_its_own_glyph() {
        let mut seen = HashSet::new();
        for k in BUTTON_KINDS {
            let g = btn_glyph(k);
            assert_ne!(g, "·", "{k} has no glyph");
            assert!(seen.insert(g), "{k} shares its glyph");
        }
        assert_eq!(btn_glyph("nope"), "·");
    }

    #[test]
    fn parts_split_trims_and_drops_empties() {
        assert_eq!(split_parts(" a , ,b,,c "), vec!["a", "b", "c"]);
        assert!(split_parts("").is_empty());
        assert!(split_parts(" , ").is_empty());
    }

    #[test]
    fn only_dividers_and_spacers_repeat() {
        assert!(repeats("|"));
        assert!(repeats("spacer"));
        assert!(!repeats("clock"));
        assert!(!repeats(""));
    }

    #[test]
    fn part_edits_survive_garbage() {
        let mut l = split_parts("a,b,c");
        for op in ["", "move", "move:x:1", "move:1", "del", "del:x", "del:99", "add", "bogus:1:2", "move:-1:0"] {
            edit_parts(&mut l, op);
            assert_eq!(l.join(","), "a,b,c", "{op:?}");
        }
    }

    #[test]
    fn moving_an_item_onto_itself_or_next_to_itself_is_a_no_op() {
        let mut l = split_parts("a,b,c");
        edit_parts(&mut l, "move:1:1");
        assert_eq!(l.join(","), "a,b,c");
        edit_parts(&mut l, "move:1:2");
        assert_eq!(l.join(","), "a,b,c");
        edit_parts(&mut l, "move:0:2");
        assert_eq!(l.join(","), "b,a,c");
    }

    #[test]
    fn spacers_may_be_added_repeatedly_but_applets_once() {
        let mut l = vec![];
        edit_parts(&mut l, "add:spacer");
        edit_parts(&mut l, "add:spacer");
        edit_parts(&mut l, "add:tray");
        edit_parts(&mut l, "add:tray");
        assert_eq!(l.join(","), "spacer,spacer,tray");
    }

    #[test]
    fn package_gallery_cards_have_positive_width() {
        for s in ["decorations", "panels", "notifications", "launchers", "osd", "polkit", "session-menu", "clipboard", "shelves", "recorder", "shortcuts", "color-pickers", "look-switchers", "weather", "animations", "icons", "cursors", "sounds", "colorschemes", "themes", "wallpapers", "unknown-kind"] {
            let (w, h) = card_dims(s);
            assert!(w > 0.0 && h >= 0.0, "{s}");
        }
        assert_eq!(card_dims("zzz"), (220.0, 80.0));
    }

    #[test]
    fn every_page_has_a_picture_and_a_known_tint() {
        let reg = Registry::load_from(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        assert!(!reg.pages.is_empty());
        for p in reg.pages.iter().map(|p| &p.page) {
            assert!(p.icon.as_deref().is_some_and(|i| kvarts_ui::glyph(i).is_some()), "{}: icon {:?}", p.id, p.icon);
            assert!(p.tint.as_deref().is_some_and(|t| kvarts_config::style::TINTS.contains(&t)), "{}: tint {:?}", p.id, p.tint);
        }
        for name in ["applications-other", "find"] {
            assert!(kvarts_ui::glyph(name).is_some(), "{name}");
        }
    }

    #[test]
    fn every_package_source_in_the_manifests_has_a_card_size() {
        // a gallery that falls through to the default size looks wrong: new kinds must be listed above
        let reg = Registry::load_from(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        for f in reg.fields().filter(|f| f.kind == Kind::Packages) {
            let src = f.source.as_deref().unwrap_or("");
            assert!(!src.is_empty(), "{} has no source", f.key);
        }
    }

    #[test]
    fn a_list_is_added_to_reordered_and_cut() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let two = l(&["us", "ru"]);
        assert_eq!(list_after(two.clone(), "add:de", Some(4)), l(&["us", "ru", "de"]));
        assert_eq!(list_after(two.clone(), "add:ru", Some(4)), two, "no item twice");
        assert_eq!(list_after(two.clone(), "add:de", Some(2)), two, "no more than fit");
        assert_eq!(list_after(two.clone(), "up:1", None), l(&["ru", "us"]));
        assert_eq!(list_after(two.clone(), "down:0", None), l(&["ru", "us"]));
        assert_eq!(list_after(two.clone(), "up:0", None), two);
        assert_eq!(list_after(two.clone(), "down:1", None), two);
        assert_eq!(list_after(two.clone(), "del:0", None), l(&["ru"]));
        assert_eq!(list_after(l(&["ru"]), "del:0", None), l(&["ru"]), "the last one stays");
    }

    #[test]
    fn manifest_fields_resolve_to_a_default_of_the_right_json_type() {
        let reg = Registry::load_from(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        assert!(reg.fields().count() > 100);
        for f in reg.fields() {
            let d = Registry::default_of(f);
            match f.kind {
                Kind::Toggle => assert!(d.is_boolean(), "{}: {d}", f.key),
                Kind::Number | Kind::Slider => assert!(d.is_number(), "{}: {d}", f.key),
                Kind::Binds | Kind::Shortcut | Kind::Commands => assert!(d.is_array(), "{}: {d}", f.key),
                Kind::Choice | Kind::Text | Kind::Password | Kind::Color | Kind::Font | Kind::Gallery | Kind::Buttons | Kind::Parts => assert!(d.is_string(), "{}: {d}", f.key),
                _ => {}
            }
        }
    }

    #[test]
    fn extracts_latest_qml_runtime_error_from_slot_journal() {
        let log = "\
INFO: slot started\n\
file:///pkg/Main.qml:12:5: ReferenceError: foo is not defined\n\
INFO: normal message\n\
file:///pkg/Main.qml:44: TypeError: Cannot read property 'bar' of null\n";
        assert_eq!(
            extract_qml_error(log, "/pkg/").as_deref(),
            Some("file:///pkg/Main.qml:44: TypeError: Cannot read property 'bar' of null")
        );
        assert_eq!(extract_qml_error("INFO: all good\n", "/pkg/"), None);
        // another package of the same process, and the colours of the journal
        assert_eq!(extract_qml_error(log, "/other/"), None);
        assert_eq!(extract_qml_error("\u{1b}[33mWARN\u{1b}[0m /pkg/M.qml: TypeError: x\n", "/pkg/").as_deref(), Some("WARN /pkg/M.qml: TypeError: x"));
    }
}

/// Recent journal lines of a standalone extension unit (for troubleshooting a disabled or failing extension).
fn ext_journal_log(id: &str, gpu: bool) -> String {
    if !kvarts_config::manifest::Manifest::valid_id(id) {
        return String::new();
    }
    let unit = if gpu { format!("kvarts-ext-gpu@{id}.service") } else { format!("kvarts-ext@{id}.service") };
    let out = std::process::Command::new("journalctl")
        .args(["--user", "-u", &unit, "--since", "-15m", "-n", "12", "-o", "cat", "--no-pager"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    strip_ansi(out.trim())
}

/// The latest QML error of the package in `dir`, from the journal of the process that runs the slot (last 10 minutes).
/// Several slots share one process, so only a line that names the package's own files is its error.
fn slot_runtime_error(slot_id: &str, dir: &std::path::Path) -> Option<String> {
    if slot_id.is_empty() || !slot_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return None;
    }
    let host = match slot_id {
        "notifications" => "launcher",
        "osd" | "session-menu" | "clipboard" | "shelf" | "overview" | "recorder" | "shortcuts" | "file-picker" | "file-manager" => "aux",
        other => other,
    };
    let unit = format!("kvarts-slot@{host}.service");
    let out = std::process::Command::new("journalctl")
        .args(["--user", "-u", &unit, "-n", "30", "--no-pager", "-o", "cat", "--since", "-10 min"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let part = |p: Option<&std::ffi::OsStr>| p.map(|s| s.to_string_lossy().into_owned());
    let (kind, id) = (part(dir.parent().and_then(|p| p.file_name()))?, part(dir.file_name())?);
    extract_qml_error(&String::from_utf8_lossy(&out.stdout), &format!("/{kind}/{id}/"))
}

/// `s` without terminal colour codes
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if it.next_if_eq(&'[').is_some() {
            while it.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
        }
    }
    out
}

fn extract_qml_error(log: &str, path: &str) -> Option<String> {
    const NEEDLES: &[&str] = &[
        "TypeError:",
        "ReferenceError:",
        "SyntaxError:",
        "is not a type",
        "Unable to assign",
        "Cannot read property",
        "is not installed",
        "Failed to load",
        "Binding loop detected",
    ];
    for line in log.lines().rev() {
        let line = strip_ansi(line);
        let t = line.trim();
        if t.contains(path) && NEEDLES.iter().any(|n| t.contains(n)) {
            let mut s: String = t.chars().take(160).collect();
            if t.chars().count() > 160 {
                s.push('…');
            }
            return Some(s);
        }
    }
    None
}

/// a number with its unit, in the language of the window; a timeout of 0 minutes means it never happens
fn show_amount(n: f64, unit: &str) -> String {
    let unit = match unit {
        "min" if n == 0.0 => return tr("never"),
        "min" => tr("min"),
        "s" => tr("s"),
        "ms" => tr("ms"),
        "px" => tr("px"),
        "pt" => tr("pt"),
        u => u.to_string(),
    };
    match unit.as_str() {
        "" => fmt_num(n),
        u if u.starts_with(' ') || u == "°" || u == "×" => format!("{}{}", fmt_num(n), u),
        u => format!("{} {}", fmt_num(n), u),
    }
}

#[cfg(test)]
mod tree_tests {
    use super::*;

    fn row(kind: i32, id: &str, title: &str, shown: bool) -> TreeItem {
        TreeItem { kind, id: ss(id), title: ss(title), shown, ..Default::default() }
    }

    #[test]
    fn sections_of_a_left_page_fold_in_their_place() {
        let model = VecModel::from(vec![row(0, "g", "G", true), row(1, "a", "A", true), row(2, "a", "One", true), row(1, "b", "B", true)]);
        let next = vec![row(0, "g", "G", true), row(1, "a", "A", true), row(1, "b", "B", true), row(2, "b", "Two", true)];
        assert!(sync_tree(&model, next.clone()));
        let seen: Vec<_> = model.iter().map(|r| (r.title.to_string(), r.shown)).collect();
        assert_eq!(seen, [("G", true), ("A", true), ("One", false), ("B", true), ("Two", true)].map(|(t, s)| (t.to_string(), s)));
        // back again before the folded row was taken out: it is used, not doubled
        assert!(sync_tree(&model, vec![row(0, "g", "G", true), row(1, "a", "A", true), row(2, "a", "One", true), row(1, "b", "B", true)]));
        assert_eq!(model.iter().filter(|r| r.title == "One" && r.shown).count(), 1);
        assert_eq!(model.row_count(), 5);
    }
}
