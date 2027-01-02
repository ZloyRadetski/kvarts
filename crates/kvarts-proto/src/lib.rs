//! Wire types shared between Kvarts daemons and shell modules.
//! Transport: one JSON object per line over a unix socket.
pub mod base64;
pub mod uri;

use serde::{Deserialize, Serialize};

/// what others see where a hidden window is; drawn by the KWin effect `kwin/veil`, without it always nothing
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look { #[default] Absent, Black, Blur }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    pub id: String,
    pub title: String,
    /// desktop file id (e.g. "firefox") or resource class as fallback
    pub app: String,
    /// raw X11/Wayland resourceClass & resourceName from KWin (for icon/desktop matching)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wm_class: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wm_name: String,
    /// resolved absolute icon path (from theme, .desktop, AppImage .DirIcon, or Wine .exe), "" if unknown
    pub icon: String,
    pub pid: u32,
    pub minimized: bool,
    pub fullscreen: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
    /// a running game (not a launcher); worked out by the daemon, see `game.rs` of kvarts-wmd
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub game: bool,
    pub attention: bool,
    /// left out of screen shares, recordings and screenshots, and by whom: "window" (by hand), "app" (the user's list of
    /// programs), "vault" (a password manager); "" = visible. The KWin script says only "window" or ""
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hidden: String,
    /// what is seen in its place while it is hidden; None = visible
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    pub skip_taskbar: bool,
    pub output: String,
    pub desktops: Vec<String>,
    /// Wayland/D-Bus global application menu coordinates (`com.canonical.dbusmenu`) when advertised by the app
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub menu_service: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub menu_path: String,
    /// frame geometry in global coordinates (for the shell's overlap logic)
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub w: i32,
    #[serde(default)]
    pub h: i32,
}

/// A frozen picture of all screens for the screenshot editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub path: String,
    /// what to begin with: "region", "window" or "screen"; "" = region;
    /// "picture" = a finished picture, whose place is the only one in `windows`
    #[serde(default)]
    pub mode: String,
    /// the windows seen in the picture, the topmost first
    #[serde(default)]
    pub windows: Vec<Frame>,
}

/// where a window is, in global coordinates
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// One item in a window's global menu bar (`com.canonical.dbusmenu`), for macOS-style top bars.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppMenuItem {
    pub id: i32,
    pub label: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub separator: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shortcut: String,
    #[serde(default)]
    pub has_children: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<AppMenuItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop {
    pub id: String,
    pub name: String,
    pub index: u32,
}

/// daemon -> shell
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// `current_layout` / `layouts` as in `Layouts`, so one line brings a new client up to date
    Snapshot {
        windows: Vec<Window>,
        active: String,
        #[serde(default)]
        current_layout: u32,
        #[serde(default)]
        layouts: Vec<Layout>,
        #[serde(default)]
        pointer: String,
        /// as in `Expected`
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        expected: Vec<Place>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        desktops: Vec<Desktop>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        current_desktop: String,
    },
    /// the windows of the last session that are about to come back, only during a login; one leaves the list when it
    /// is in its place, all of them half a minute after the start
    Expected { places: Vec<Place> },
    Upsert { window: Window },
    Remove { id: String },
    Active { id: String },
    /// icons of applications may have changed on disk (an entry, a picture, the theme): what was looked up is out of
    /// date. The windows' own icons come as `Upsert`s before it.
    Icons {},
    /// the pointer moved to another screen
    Pointer { output: String },
    /// The user's binding for moving, resizing or closing a window was used on a layer window of the shell, which KWin
    /// cannot move. `act`: "move", "resize", "close", or "end" when the button is let go; `x`, `y` on `output`.
    /// `serial` is one press: an "end" may overtake its beginning.
    Surface { serial: u32, act: String, x: f64, y: f64, output: String },
    /// a global shortcut registered by the KWin script fired
    /// `output`: the screen under the pointer at that moment ("" when unknown)
    Shortcut {
        name: String,
        #[serde(default)]
        output: String,
    },
    /// a fresh picture of a window (a PNG file), answering `Command::Thumbs`; path "" = it is gone, the window was hidden
    Thumb { id: String, path: String },
    /// the keyboard layouts and the one in use (sent on every change, and in a new client's snapshot)
    Layouts { current: u32, layouts: Vec<Layout> },
    /// virtual desktops and the active one (sent on every change, and in a new client's snapshot)
    Desktops { current: String, desktops: Vec<Desktop> },
    /// global application menu bar of the active window (`com.canonical.dbusmenu`)
    AppMenu { window: String, items: Vec<AppMenuItem> },
    /// lazy-expanded submenu children of `parent` for `window`
    AppMenuSub { window: String, parent: i32, items: Vec<AppMenuItem> },
    /// the screens, answering `Command::Outputs` (and sent again after `Command::ConfigureOutputs`)
    Outputs { outputs: Vec<Output> },
    /// answering `Command::Brightness`
    Brightness { displays: Vec<Backlight> },
    /// the mouse shortcuts are (no longer) bound
    MousePaused { on: bool },
    /// the result of `Command::ConfigureOutputs`
    OutputsApplied { ok: bool },
    /// the answer to `Command::PickColor`: "#rrggbb", null when cancelled
    ColorPicked { color: Option<String> },
    /// answering `Command::Shortcuts`: what the keys do right now, in the user's language
    Shortcuts { groups: Vec<ShortcutGroup> },
}

/// Actions that belong together, as on the Shortcuts page of Settings; only those that have keys.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShortcutGroup {
    pub title: String,
    pub items: Vec<ShortcutItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub title: String,
    /// "Meta+Shift+S", "Meta+LMB", "TitleWheel"
    pub keys: Vec<String>,
}

/// One display mode (resolution and refresh rate) of a screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputMode {
    /// opaque, as the backend names it; give it back in `Output::mode`
    pub id: String,
    pub w: i32,
    pub h: i32,
    pub hz: f64,
}

/// What a screen can do beyond its mode: None = this screen has no such setting.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub hdr: Option<bool>,
    /// wide color gamut
    pub wcg: Option<bool>,
    /// how bright ordinary (non-HDR) content is while HDR is on, nits
    pub sdr_brightness: Option<u32>,
    /// percent, when the compositor controls it (HDR screens, laptop panels)
    pub brightness: Option<u32>,
    /// "never" | "always" | "automatic"
    pub vrr: Option<String>,
    /// "automatic" | "full" | "limited"
    pub rgb_range: Option<String>,
}

/// A connected screen, as the backend (kvarts-wmd) sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    /// connector, e.g. "DP-1"
    pub name: String,
    /// "Manufacturer Model" from the EDID, else the connector name
    pub title: String,
    pub enabled: bool,
    /// position in the global logical space
    pub x: i32,
    pub y: i32,
    /// `OutputMode::id` of the mode in use
    pub mode: String,
    pub scale: f64,
    /// "none", "left", "inverted" or "right"
    pub rotation: String,
    /// 1 = primary (the panel and new windows go there first); 0 = not set
    pub priority: u32,
    pub modes: Vec<OutputMode>,
    #[serde(default)]
    pub picture: Picture,
}

impl Default for Output {
    fn default() -> Self {
        Output { name: String::new(), title: String::new(), enabled: false, x: 0, y: 0, mode: String::new(), scale: 1.0, rotation: "none".into(), priority: 0, modes: vec![], picture: Default::default() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// short name, e.g. "us", "ru"
    pub short: String,
    pub variant: String,
    /// display name, e.g. "Russian"
    pub name: String,
}

/// A screen whose brightness can be set: a laptop panel or a monitor that speaks DDC/CI
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backlight {
    pub id: String,
    /// connector and model, "" for a laptop panel
    pub name: String,
    pub percent: u32,
}

/// shell -> daemon
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// answered with `Event::Shortcuts`
    Shortcuts,
    Activate { id: String },
    Close { id: String },
    Minimize { id: String },
    Restore { id: String },
    /// switch to virtual desktop `id`
    SwitchDesktop { id: String },
    /// move window `id` to virtual desktop `desktop` ("" = on all desktops)
    MoveToDesktop { id: String, desktop: String },
    /// fetch the active window's global menu bar; answered with `Event::AppMenu`
    AppMenuRefresh,
    /// expand lazy submenu `id` of `window`'s global menu (empty = active); answered with `Event::AppMenuSub`
    AppMenuExpand { #[serde(default)] window: String, id: i32 },
    /// activate item `id` in `window`'s global menu (empty = active)
    AppMenuTrigger { #[serde(default)] window: String, id: i32 },
    /// the dock tells where the taskbar icon of these windows is (output-relative pixels), so a
    /// minimising window can fly there; handled by kvarts-wmd itself, KWin's script never sees it
    Icon { ids: Vec<String>, output: String, x: i32, y: i32, w: i32, h: i32 },
    /// take pictures of these windows (taskbar previews); handled by kvarts-wmd itself
    Thumbs { ids: Vec<String> },
    /// SIGKILL the processes behind these windows (a hung app); handled by kvarts-wmd itself
    Kill { ids: Vec<String> },
    /// switch to the next keyboard layout; handled by kvarts-wmd itself
    NextLayout,
    /// switch to the layout at this index of `Event::Layouts`
    SetLayout { index: u32 },
    /// ask for the screens; answered with `Event::Outputs`; handled by kvarts-wmd itself
    Outputs,
    /// apply this layout of the screens atomically (enable, mode, scale, rotation, position, primary);
    /// answered with `Event::OutputsApplied`, then `Event::Outputs`; handled by kvarts-wmd itself
    ConfigureOutputs { outputs: Vec<Output> },
    /// the same, on trial: unless `KeepOutputs` says so within `seconds`, kvarts-wmd puts back what was there.
    /// Answered with `Event::OutputsApplied`, then `Event::Outputs`; handled by kvarts-wmd itself
    TryOutputs { outputs: Vec<Output>, seconds: u32 },
    /// the answer to a trial: keep the new layout, or go back now. Answered like `TryOutputs`
    KeepOutputs { keep: bool },
    /// ask for the screens whose brightness can be set; answered with `Event::Brightness`; handled by kvarts-wmd itself
    Brightness,
    SetBrightness { id: String, percent: u32 },
    /// bind no mouse shortcuts while a new one is recorded; answered with `Event::MousePaused`; handled by kvarts-wmd itself
    MousePause { on: bool },
    /// the eyedropper: the user clicks a point of the screen; answered with `Event::ColorPicked`; handled by kvarts-wmd itself
    PickColor,
    /// the next new windows of these programs go to these places (each place is used once, within a minute);
    /// no places = the user called it off (ends `Event::Expected`)
    Expect { places: Vec<Place> },
    /// leave these windows out of screen shares, recordings and screenshots, or show them again;
    /// `look`: what is seen instead of them, None = as before or as the settings say
    Hide { ids: Vec<String>, on: bool, #[serde(default, skip_serializing_if = "Option::is_none")] look: Option<Look> },
    /// the same for notifications; from the settings (`privacy.hide_notifications`), no client may send it
    HideNotifications { on: bool },
}

/// Where a window was, for `Command::Expect`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// `Window::app`
    pub app: String,
    pub output: String,
    /// empty = on all desktops
    pub desktops: Vec<String>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub minimized: bool,
    pub maximized: bool,
}

// ---- notifications -------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notification {
    pub id: u32,
    pub app: String,
    pub icon: String,
    /// an icon name, or the absolute path of a picture
    pub image: String,
    /// the size of that picture, 0 = not a picture or unknown
    pub image_w: u32,
    pub image_h: u32,
    /// what it is about: absolute paths of local files
    pub files: Vec<String>,
    /// "screenshot", "screenshot-copy" (in the clipboard only, its file is a temporary one), "recording"; "" = anything
    /// else. Only our own daemons can set it.
    pub kind: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    /// the sender takes a click on the notification itself (the "default" action, not listed in `actions`)
    pub has_default: bool,
    /// desktop file id of the sender, "" when it did not say
    pub desktop: String,
    /// 0 low, 1 normal, 2 critical
    pub urgency: u8,
    /// effective lifetime in ms, 0 = until dismissed
    pub timeout_ms: u32,
    /// how much of it was left when this was sent
    pub left_ms: u32,
    /// its time stands still: the pointer is over it
    pub held: bool,
}

/// A notification as it is kept after its popup is gone
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryItem {
    #[serde(flatten)]
    pub notification: Notification,
    /// unix time, seconds
    pub time: u64,
    pub seen: bool,
}

/// What can be done with files outside the file manager (a notification about them, the shelf).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAct {
    /// in the file manager, selected; the folder when the file is gone
    Reveal,
    Open,
    /// onto the clipboard
    Copy,
    /// the first one, in the screenshot editor
    Edit,
    /// put on the shelf
    Shelf,
    /// a temporary picture into the folder of the screenshots
    Save,
    /// pack into an archive beside the first one
    Archive,
    Trash,
}

/// `Image`: a copy the shelf keeps itself, of something that has no lasting file
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShelfKind {
    #[default]
    File,
    Image,
    Text,
    Link,
}

/// One thing on the shelf
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfItem {
    pub id: u64,
    pub kind: ShelfKind,
    /// "" for a text and a link
    pub path: String,
    pub text: String,
    pub name: String,
    /// stays when it is taken
    pub pinned: bool,
    /// the file is the shelf's own copy
    pub own: bool,
    /// the file is not there any more (or its disk is not)
    pub missing: bool,
    pub is_dir: bool,
    pub size: u64,
    pub icon: String,
    pub thumb: String,
}

/// Whether the shelf is on the screen and where
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfView {
    pub open: bool,
    /// at the edge of the screen, out of the way
    pub folded: bool,
    /// `x`, `y` are the pointer, not a corner: it was called there
    pub near: bool,
    /// called by its shortcut: it takes the keyboard
    pub keys: bool,
    pub x: f64,
    pub y: f64,
    /// "" = it was never placed
    pub output: String,
}

/// notifyd -> shell
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NotifEvent {
    /// `history` is oldest first
    Snapshot { notifications: Vec<Notification>, history: Vec<HistoryItem>, dnd: bool },
    History { history: Vec<HistoryItem>, dnd: bool },
    Notify { notification: Notification },
    Close { id: u32 },
    /// the time of a popup stopped (`held`) or goes on, with so much left
    Time { id: u32, left_ms: u32, held: bool },
}

/// shell -> notifyd
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum NotifCommand {
    Dismiss { id: u32 },
    Invoke { id: u32, action: String },
    /// do something with the files of a notification, on screen or in the history
    Files { id: u32, what: FileAct },
    /// the pointer is over its popup: it stays until this is taken back
    Hold { id: u32, on: bool },
    DismissAll,
    /// remove one entry of the history
    Forget { id: u32 },
    ClearHistory,
    /// bring back what the last `forget` or `clear_history` removed, for up to 30 seconds
    Undo,
    /// the list was looked at
    Seen,
    /// do not disturb: no popups and no sounds, except for critical ones
    SetDnd { on: bool },
}

// ---- session --------------------------------------------------------------

/// shell -> sessiond (session.sock): the commands end or pause the session
/// what a `KeepAwake` holds back; `Screen` includes `Sleep`
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Awake {
    Sleep,
    Screen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum SessionCommand {
    Lock,
    Logout,
    Suspend,
    Hibernate,
    Reboot,
    Poweroff,
    /// power off when this time is up; replaces a timer already set
    PoweroffIn { seconds: u64 },
    /// reboot once into the Easy Anti-Cheat boot entry (CachyOS), for the games that need it
    Fortnite,
    /// Power button pressed (dispatched according to `power.button`)
    PowerKey,
    CancelTimer,
    /// "really?" is to be asked about `what` ("logout", "reboot", "poweroff"): every listener hears it, the session
    /// menu puts the question
    Ask { what: String },
    /// held by this connection until `AllowSleep` or until it closes
    KeepAwake {
        what: Awake,
        #[serde(default)]
        reason: String,
    },
    AllowSleep,
    /// the user's own switch: held by the service until set again, for the whole session; none lets go
    StayAwake { what: Option<Awake> },
}

/// sessiond -> shell; `poweroff_at` is in seconds since 1970, none when no timer is set
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    /// `awake`: the strongest thing held by a `KeepAwake` or by a program right now
    /// `stay`: the user's own switch (`StayAwake`)
    Snapshot { poweroff_at: Option<u64>, awake: Option<Awake>, stay: Option<Awake> },
    /// someone called `SessionCommand::Ask`
    Ask { what: String },
}

// ---- configuration -------------------------------------------------------

/// configd -> shell. `values` is nested JSON: schema defaults, the global theme and the active profile;
/// `values.screens.<connector>` holds what differs on each monitor, `values.profile` the active profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfigEvent {
    /// `values` are the saved ones; `preview` = what is being edited right now, to be laid over them
    Snapshot {
        values: serde_json::Value,
        #[serde(default, skip_serializing_if = "ConfigPreview::is_empty")]
        preview: ConfigPreview,
    },
    /// the preview changed (the saved values did not); replaces the previous one, empty = none
    Preview(ConfigPreview),
}

/// Values shown on the running shell while they are still being edited: never written anywhere, no `apply`
/// command runs. Only what differs from the saved settings, by dotted key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigPreview {
    pub values: std::collections::BTreeMap<String, serde_json::Value>,
    /// by monitor id: its own values; null = it follows the profile again
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub monitors: std::collections::BTreeMap<String, std::collections::BTreeMap<String, serde_json::Value>>,
}
impl ConfigPreview {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.monitors.is_empty()
    }
}

/// shell -> configd
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ConfigCommand {
    /// `screen` = a connector name (`DP-1`): set the value for that monitor only (`scope = "monitor"` keys)
    Set {
        key: String,
        value: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<String>,
    },
    /// forget a value (on one monitor: it follows the profile again)
    Reset {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<String>,
    },
    /// replace this connection's preview (empty = drop it); it is dropped too when the connection closes.
    /// Refused to the processes of the shell slots.
    Preview(ConfigPreview),
    /// switch to a profile, creating it (empty, or as a copy of `copy_from`) if it does not exist
    Profile {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        copy_from: Option<String>,
    },
}

// ---- shell state and slot supervision ---------------------------------------

/// shelld -> UI slots (shell.sock): the state the slots share. Every slot is its own process, so what used to
/// be a QML singleton (is the launcher open?) lives here. Sent on connect and after every change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShellEvent {
    /// `popup`: the name of the open popup ("" = none; one at a time, names are `popup` in slots.toml);
    /// `output`: the screen it was asked for ("" = no preference);
    /// `revealed`: true once the core session slots (wallpaper + panel) are alive for synchronized startup animation
    Snapshot { popup: String, output: String, #[serde(default)] revealed: bool },
    /// a slot has just started an application (`ShellCommand::Launched`): the taskbar shows it until its window comes
    Launched { app: String },
    /// only to the picker host (`ShellCommand::PickHost`): the request its window serves; None = close it
    Picker { request: Option<PickRequest> },
    /// only to the client that asked (`ShellCommand::Pick`): what the user does in the picker window
    Picked { tag: String, value: String, state: PickState },
    /// only to the screen picker host (`ShellCommand::ScreenPickHost`): active region/window/output selection; None = close it
    ScreenPicker { request: Option<ScreenPickRequest> },
    /// only to the client that asked (`ShellCommand::ScreenPick`): what the user selected
    ScreenPicked { tag: String, #[serde(default)] result: Option<ScreenPickResult>, state: PickState },
    /// only to the screen picker host: open the screenshot annotation editor for this PNG
    ShotEdit(Shot),
    /// only to the client that sent `ShellCommand::ShotEdit`: whether there is an editor and it got the picture
    ShotTaken { ok: bool },
}

/// What a picker window chooses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickKind {
    #[default]
    Color,
    /// a font family
    Font,
    /// an application: the id of its desktop file
    App,
    /// an icon: a name of the icon theme or a picture's path
    Icon,
    /// a time zone: its IANA name
    Zone,
}

/// The one picker window on screen. A colour is `#rrggbb`, or `#rrggbbaa` when `alpha` allows transparency; a font
/// is the name of its family.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PickRequest {
    /// the host's answers name it, so a late one cannot reach the next request
    pub id: u64,
    pub kind: PickKind,
    /// what is chosen when the window opens ("" = none yet)
    pub value: String,
    /// an alpha strip is offered
    pub alpha: bool,
    /// ready colours of the asker, offered instead of the theme's (empty = the theme's)
    pub palette: Vec<String>,
    /// what it is chosen for, already translated
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickState {
    /// the colour while it is being chosen; more follow
    Live,
    /// the user kept it: the request is over
    Accept,
    /// nothing is to change, restore the old colour: the request is over
    Cancel,
    /// there is no shell to show a picker: the request is over
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenPickMode {
    Region,
    Window,
    Output,
}

/// What the screen picker host (`kvarts-slot@wallpaper`) needs to show an overlay selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenPickRequest {
    pub id: u64,
    pub modes: Vec<ScreenPickMode>,
    #[serde(default)]
    pub title: String,
    /// Optional frozen workspace PNG path to display beneath the overlay.
    #[serde(default)]
    pub freeze: String,
    /// the program that will get the picture: a desktop-file id, "" = a program nobody could name, absent = Kvarts itself
    #[serde(default)]
    pub app: Option<String>,
    /// the pick starts a screen recording: the overlay offers its sound and picture switches
    #[serde(default)]
    pub record: bool,
}

/// The user's selection from the screen picker overlay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenPickResult {
    /// Global compositor coordinates (x, y, w, h) + the output name where selection happened.
    Region { output: String, x: i32, y: i32, w: i32, h: i32 },
    Window { id: String, title: String, output: String },
    Output { name: String },
}

/// UI slots (and `kvarts-ctl`) -> shelld
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ShellCommand {
    /// open the popup if closed, close it if open (opening one closes the other)
    Toggle { popup: String },
    Set { popup: String, open: bool },
    /// this slot has started the application with this desktop-file id; told to every slot
    Launched { app: String },
    /// a slot process is alive and its main thread runs (every few seconds); silence = hung
    Alive { slot: String, pid: u32 },
    /// a package of the slot could not be loaded (QML error); the slot already runs the default instead
    LoadFailed { slot: String, url: String, reason: String },
    /// systemd gave up restarting the slot (`OnFailure=` of kvarts-slot@.service, run by `kvarts-ctl slot-failed`)
    SlotFailed { slot: String },
    /// this connection shows the picker windows (only the process of the wallpaper slot may say so)
    PickHost,
    /// open a picker window (colour, font). One at a time: the previous request ends. `tag` comes back in `Picked`.
    /// The request is cancelled when this connection closes.
    Pick {
        tag: String,
        #[serde(default)]
        kind: PickKind,
        #[serde(default)]
        value: String,
        #[serde(default)]
        alpha: bool,
        #[serde(default)]
        palette: Vec<String>,
        #[serde(default)]
        title: String,
    },
    /// the asker no longer wants it
    PickCancel { tag: String },
    /// from the picker host: what the user does (`state` is live, accept or cancel)
    PickAnswer { id: u64, value: String, state: PickState },
    /// this connection shows the fullscreen screen-pick overlay (only the wallpaper slot may register)
    ScreenPickHost,
    /// ask the user to pick a screen region, window, or output. `tag` comes back in `ScreenPicked`.
    ScreenPick {
        tag: String,
        #[serde(default)]
        modes: Vec<ScreenPickMode>,
        #[serde(default)]
        title: String,
        #[serde(default)]
        freeze: String,
        /// see `ScreenPickRequest::app`
        #[serde(default)]
        app: Option<String>,
        /// see `ScreenPickRequest::record`
        #[serde(default)]
        record: bool,
    },
    /// cancel a pending screen pick
    ScreenPickCancel { tag: String },
    /// from the screen picker host: user accepted or cancelled
    ScreenPickAnswer {
        id: u64,
        #[serde(default)]
        result: Option<ScreenPickResult>,
        state: PickState,
    },
    /// ask the wallpaper host to open the screenshot annotation editor for a captured PNG
    ShotEdit(Shot),
}

// ---- password requests (polkit) ----------------------------------------------

/// the request on screen (kvarts-authd); the others wait their turn
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthRequest {
    /// commands name it, so a late click cannot answer the next request
    pub id: u64,
    pub message: String,
    pub action: String,
    pub icon: String,
    pub users: Vec<String>,
    pub user: usize,
    pub prompt: String,
    /// hide what is typed
    pub secret: bool,
    /// an answer is wanted now (false while one is being checked)
    pub waiting: bool,
    pub failed: bool,
    /// what the system added ("" = nothing)
    pub info: String,
    /// the technical side of `info`, for "Details" ("" = nothing)
    #[serde(default)]
    pub detail: String,
    /// who asks, from the process itself: its application's name, its file name, or the whole path of a program that is
    /// not installed system-wide ("" = not known)
    #[serde(default)]
    pub program: String,
    #[serde(default)]
    pub program_path: String,
    #[serde(default)]
    pub program_icon: String,
    /// the program is installed system-wide
    #[serde(default)]
    pub program_installed: bool,
}

/// authd -> the polkit slot (auth.sock)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthEvent {
    Snapshot { request: Option<AuthRequest> },
}

/// the polkit slot -> authd. No `Debug` on purpose: `text` is a password and must never reach a log.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum AuthCommand {
    Submit { id: u64, text: String },
    Cancel { id: u64 },
    SelectUser { id: u64, user: usize },
}

// ---- network (system proxy) --------------------------------------------------

// ---- the network (netd, nm.sock): NetworkManager for the panel's applet --------------------------------------

/// a connection that is up or coming up
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NmLink {
    /// NetworkManager's object path of the active connection
    pub id: String,
    pub name: String,
    /// "wired", "wifi" or "vpn"
    pub kind: String,
    pub device: String,
    pub connecting: bool,
    /// bytes per second
    pub rx: u64,
    pub tx: u64,
    pub signal: u8,
    pub ip: String,
    pub gateway: String,
    pub dns: String,
    pub mac: String,
    /// Mbit/s
    pub speed: u32,
    pub security: String,
    /// this computer is the access point
    pub hotspot: bool,
}

/// what can be connected: a wireless network in reach, or a saved wired or VPN connection that is down
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NmNetwork {
    /// device + name (a saved connection: its path): stays the same while the list changes
    pub key: String,
    /// "wifi", "wired" or "vpn"
    pub kind: String,
    pub ssid: String,
    pub device: String,
    pub signal: u8,
    /// "" = open
    pub security: String,
    /// there is a saved connection for it
    pub saved: bool,
    pub band: String,
}

/// a saved network as a QR code a phone reads; holds the password
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NmShare {
    pub ssid: String,
    pub password: String,
    /// rows of '1' (dark) and '0'
    pub qr: Vec<String>,
}

impl std::fmt::Debug for NmShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NmShare").field("ssid", &self.ssid).finish_non_exhaustive()
    }
}

/// a saved Wi-Fi network (even when out of range)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NmSaved {
    pub path: String,
    pub ssid: String,
    pub security: String,
    pub autoconnect: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NmState {
    /// NetworkManager is running
    pub available: bool,
    /// there is a wireless card
    pub wifi: bool,
    pub wifi_enabled: bool,
    pub airplane: bool,
    pub scanning: bool,
    pub links: Vec<NmLink>,
    pub networks: Vec<NmNetwork>,
    pub saved: Vec<NmSaved>,
    /// "password" | "failed": what the last request came to
    pub error: String,
    /// the network the error is about
    pub error_ssid: String,
    /// human-readable detail for the error
    pub error_detail: String,
    pub share: Option<NmShare>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NmEvent {
    Snapshot { state: NmState },
}

/// no `Debug`: one of them carries a password
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum NmCommand {
    /// the menu is open: read often and look for networks (says it again every few seconds)
    Watch,
    /// explicitly trigger a Wi-Fi rescan right now
    Scan,
    Wifi { on: bool },
    Airplane { on: bool },
    Hotspot { on: bool },
    Connect { ssid: String, device: String, password: Option<String> },
    /// connect to a hidden Wi-Fi network (`security`: "" | "wpa" | "sae")
    ConnectHidden { ssid: String, #[serde(default)] device: String, #[serde(default)] security: String, password: Option<String> },
    Disconnect { id: String },
    /// bring up a saved wired or VPN connection (`NmNetwork::key`)
    Activate { id: String },
    Forget { ssid: String },
    /// enable or disable automatic connection for a saved Wi-Fi network
    SetAutoconnect { ssid: String, on: bool },
    /// show the QR code of a saved network; "" closes it
    Share { ssid: String },
    ClearError,
}

// ---- bluetooth (bt.sock, kvarts-netd) -------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BtDevice {
    pub address: String,
    pub name: String,
    /// BlueZ's icon name ("audio-headset", "input-mouse", …), may be empty
    pub icon: String,
    pub paired: bool,
    pub connected: bool,
    /// being paired or connected by us right now
    pub busy: bool,
    /// per cent, when the device reports it
    pub battery: Option<u8>,
}

/// what pairing waits for
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BtAsk {
    pub address: String,
    pub name: String,
    /// "confirm" (yes or no; `code` may be empty), "show" (type `code` on the device), "pin", "passkey"
    pub kind: String,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BtState {
    /// there is an adapter
    pub available: bool,
    pub powered: bool,
    pub scanning: bool,
    pub discoverable: bool,
    pub adapter_name: String,
    pub adapter_address: String,
    pub devices: Vec<BtDevice>,
    pub ask: Option<BtAsk>,
    /// "" or "failed", about `error_name`
    pub error: String,
    pub error_name: String,
    pub error_detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BtEvent {
    Snapshot { state: BtState },
    /// a command about one device (or the adapter: empty address) has ended
    Done { address: String, ok: bool, error: String },
}

/// no `Debug`: an answer carries a PIN
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum BtCommand {
    /// the menu is open: read often (says it again every few seconds)
    Watch,
    Power { on: bool },
    Discoverable { on: bool },
    /// look for new devices for 30 s
    Scan { on: bool },
    /// pair first if needed
    Connect { address: String },
    /// also gives up a pairing that is under way
    Disconnect { address: String },
    Forget { address: String },
    /// the answer to `BtState::ask`
    Answer { ok: bool, #[serde(default)] code: String },
    ClearError,
}

/// The result of the last proxy check (a request through the proxy, or a plain connection when only the proxy's
/// reachability is tested).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyCheck {
    pub ok: bool,
    /// the external address seen through the proxy ("" when not asked or unknown)
    pub ip: String,
    /// why it failed ("" when `ok`)
    pub error: String,
    /// unix time of the check
    pub at: u64,
}

/// netd -> shell and CLI (net.sock)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NetEvent {
    /// the proxy as netd last applied it. `env` is what a program started now should get
    /// (`name -> value`, `null` = remove the variable): the shell passes it to the programs it launches,
    /// because a slot process keeps the environment it was started with.
    Snapshot {
        /// "off", "manual" or "pac"
        mode: String,
        /// is a proxy in force (mode is not off and the settings are usable)
        active: bool,
        /// "host:port" of the main proxy, or the PAC address, for a tooltip
        summary: String,
        #[serde(default)]
        last_check: Option<ProxyCheck>,
        #[serde(default)]
        env: std::collections::BTreeMap<String, Option<String>>,
    },
    /// the answer to `NetCommand::InstallShellIntegration`: the files that were changed (empty = nothing to do)
    ShellIntegration { ok: bool, message: String },
    /// the answer to `NetCommand::HttpFetch` (requires `net.internet`)
    HttpResponse {
        id: String,
        ok: bool,
        status: u16,
        body: String,
        content_type: String,
        error: String,
    },
}

/// shell, Settings and `kvarts-ctl` -> netd
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum NetCommand {
    /// test the proxy now (a request through it); the result arrives in `NetEvent::Snapshot::last_check`
    Check,
    /// add the line that reads `$XDG_RUNTIME_DIR/kvarts/proxy.env` to the config of the shells that are installed
    InstallShellIntegration,
    /// apply the settings again (after something outside changed them)
    Apply,
    /// controlled HTTP(S) GET request through the active system proxy (requires `net.internet`)
    HttpFetch {
        id: String,
        url: String,
        #[serde(default)]
        headers: Vec<(String, String)>,
        /// cache response in memory for this many seconds (0 = no cache, capped at 3600)
        #[serde(default)]
        cache_secs: u32,
        /// maximum response size in bytes (0 = default 256 KiB, capped at 2 MiB)
        #[serde(default)]
        max_bytes: usize,
    },
}

// ---- search (the launcher) ------------------------------------------------

/// shell -> searchd (search.sock)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum SearchCommand {
    /// `filter`: all | app | img | file | rec
    Query { seq: u64, text: String, filter: String, limit: usize },
    /// the user opened a hit: it ranks higher next time
    Used { kind: String, id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    /// app | file | image | folder | setting | action
    pub kind: String,
    /// desktop id, path, settings page or action id
    pub id: String,
    pub name: String,
    pub detail: String,
    pub icon: String,
}

/// what the text itself answers: a sum, an amount in another currency
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    /// calc | money | pending | error
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// what Enter puts on the clipboard, "" for none
    pub copy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchEvent {
    Snapshot {},
    Results { seq: u64, hits: Vec<Hit>, answer: Option<Answer> },
}

// ---- clipboard history (Super+V) --------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipItem {
    pub id: u64,
    /// the text; for files the `text/uri-list`; for an image a key made of its hash (the search matches "image")
    pub text: String,
    /// unix time, seconds, of the last copy
    pub time: u64,
    pub pinned: bool,
    /// "text", "image" or "files"
    #[serde(default = "clip_text")]
    pub kind: String,
    /// an image: the file clipd keeps it in (under the runtime dir, so it is gone with the session)
    #[serde(default)]
    pub path: String,
}

fn clip_text() -> String {
    "text".into()
}

fn one() -> u64 {
    1
}

fn default_true() -> bool {
    true
}

/// shell -> clipd (clip.sock). `Push` comes from the watcher that clipd itself starts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ClipCommand {
    Push {
        text: String,
        #[serde(default = "clip_text")]
        kind: String,
        #[serde(default)]
        path: String,
    },
    /// put the item on the clipboard (and to the top of the list)
    Copy { id: u64 },
    Delete { id: u64 },
    Pin { id: u64, pinned: bool },
    /// forget everything except pinned items
    Clear,
    /// bring back what the last `delete` or `clear` removed, for up to 30 seconds
    Undo,
}

/// clipd -> shell: the whole list, newest first, on connect and after every change
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipEvent {
    Items { items: Vec<ClipItem> },
}

// ---- screen streams (kvarts-wmd, cast.sock) ----------------------------------

/// What a stream shows. Only `kvarts-wmd` may ask KWin for one, so it hands the PipeWire node out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CastTarget {
    /// the user picks it on the screen
    Ask { modes: Vec<ScreenPickMode> },
    /// a monitor by its connector name
    Output { name: String },
}

/// recordd -> wmd. One connection holds one stream: closing the connection ends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum CastCommand {
    Open {
        target: CastTarget,
        cursor: bool,
        /// for the instant replay, not for a recording
        #[serde(default)]
        replay: bool,
    },
}

/// wmd -> recordd
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CastEvent {
    /// the first line of a connection
    Ready,
    /// `width`/`height` are 0 when KWin does not say (a window)
    Opened {
        node: u32,
        width: i32,
        height: i32,
        /// what is recorded, without the title of a window
        #[serde(default)]
        what: Option<ScreenPickResult>,
    },
    /// the user picked nothing
    Cancelled,
    Failed { error: String },
    /// the monitor or the window is gone
    Closed,
}

// ---- who is watching the screen and using the camera (kvarts-wmd, privacy.sock) ----------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreencastKind {
    /// a program got it through the portal (a call, a browser, OBS)
    Share,
    /// our own recording
    Recording,
    /// our own instant replay
    Replay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreencastTarget {
    Output { name: String },
    /// by id only: the title is for those who may read windows
    Window { id: String },
    Region { output: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Screencast {
    pub id: u64,
    pub kind: ScreencastKind,
    /// a desktop-file id; "" = unknown (or our own)
    pub app: String,
    pub target: ScreencastTarget,
    /// unix seconds
    pub since: u64,
}

/// a program that opened a camera itself; those that go through PipeWire are seen there
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CameraUse {
    /// a Flatpak id or the name of the program's file
    pub app: String,
    /// the camera's name
    pub device: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum PrivacyCommand {
    /// end a share; our own recording and replay are stopped through `record.sock`
    Stop { id: u64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PrivacyEvent {
    /// `screen`: something other than the instant replay is watching it. `camera`: a program holds a camera device open.
    /// The lists are empty without the permission `privacy`
    State { screen: bool, casts: Vec<Screencast>, camera: bool, cameras: Vec<CameraUse> },
}

// ---- recording and instant replay (kvarts-recordd, record.sock) --------------

/// UI, shortcuts -> recordd
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum RecordCommand {
    /// switch the replay buffer for this session; no `on` = the other way
    Replay {
        #[serde(default)]
        on: Option<bool>,
    },
    /// keep the last moments as a file; no `secs` = the whole buffer
    Save {
        #[serde(default)]
        secs: Option<u32>,
    },
    /// start an ordinary recording, or stop the running one. `target`: "region", "window", "screen", "" = ask
    Record {
        #[serde(default)]
        target: String,
    },
    Stop,
    /// leave a stretch out of the running recording; no `on` = the other way
    Pause {
        #[serde(default)]
        on: Option<bool>,
    },
    /// silence the microphone in the running recording, the setting stays; no `on` = the other way
    Mute {
        #[serde(default)]
        on: Option<bool>,
    },
    /// the microphone setting; no `on` = the other way
    Mic {
        #[serde(default)]
        on: Option<bool>,
    },
    /// ask how full the buffer is now (nothing is sent on its own: a counter would wake the panel for nothing)
    Measure,
    /// show the newest clip in the file manager; without one, the folder of the clips
    Reveal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayState {
    #[default]
    Off,
    /// on, but no game is running ("only in games")
    Waiting,
    /// on, but the screen is locked: the buffer was wiped
    Locked,
    Starting,
    On,
}

/// Everything the UI shows about recording.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordState {
    pub replay: ReplayState,
    /// unix time, seconds, the buffer was started
    pub replay_since: u64,
    /// how long the buffer is, seconds
    pub replay_secs: u32,
    /// the most the buffer can take with the settings of now, MiB
    pub replay_max_mb: u32,
    /// how long and how large it was at the last `Measure`
    pub filled_secs: u32,
    pub filled_mb: u32,
    pub saving: bool,
    pub recording: bool,
    /// unix time, seconds; it moves on by the length of every pause, so `now - recording_since` is what the file holds
    pub recording_since: u64,
    /// unix time, seconds, the recording was paused; 0 = it runs
    pub paused_at: u64,
    /// the recording has a microphone, and whether it is silenced
    pub recording_mic: bool,
    pub muted: bool,
    /// what is recorded (global coordinates for a region), without the title of a window
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recording_what: Option<ScreenPickResult>,
    /// the microphone is being captured right now
    pub mic_live: bool,
    /// e.g. "H.264 · NVENC", "" while nothing is encoded
    pub encoder: String,
    /// the newest file
    pub last: String,
    /// why the last thing asked for did not work; "" = it did
    pub error: String,
}

/// recordd -> UI: on connect and after every change
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecordEvent {
    State { state: RecordState },
}

/// One audio input of a recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioInput {
    /// true = what an output device plays, false = a microphone
    pub playback: bool,
    /// PipeWire node name; "" = the default device, also after it changes
    #[serde(default)]
    pub device: String,
    /// 1.0 = as it is
    pub volume: f64,
}

/// What `kvarts-record-engine` does with the encoded picture and sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EngineSink {
    /// keep the last `secs`, at most `max_mb`; `disk` = a folder for the buffer instead of memory
    Replay { secs: u32, max_mb: u32, disk: Option<String> },
    File { path: String },
}

/// recordd -> engine: the first line on its stdin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineJob {
    /// PipeWire node of the picture
    pub node: u32,
    pub fps: u32,
    /// the picture is scaled down to this height; 0 = as it is
    pub height: u32,
    /// "h264", "hevc" or "av1"; H.264 is used when the card has no other
    pub codec: String,
    /// encode on the processor even if the card can
    pub software: bool,
    /// the ceiling of the video bitrate
    pub kbps: u32,
    /// constant quality, 0-51, smaller is better
    pub cq: u32,
    pub audio: Vec<AudioInput>,
    /// a track per input instead of one mixed track
    pub separate: bool,
    pub audio_kbps: u32,
    pub sink: EngineSink,
}

/// recordd -> engine: the further lines. The end of stdin is `Stop`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum EngineCommand {
    Save { path: String, secs: u32 },
    Limit { secs: u32, max_mb: u32 },
    Measure,
    /// a file: leave out what comes until `Pause { on: false }`
    Pause { on: bool },
    /// silence the microphones
    Mute { on: bool },
    Stop,
}

/// engine -> recordd: lines on its stdout
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineEvent {
    /// the first picture is encoded
    Started { encoder: String },
    Saved { path: String, secs: u32 },
    SaveFailed { error: String },
    Filled { secs: u32, mb: u32 },
    /// an input is missing or broken; the rest goes on
    Warning { error: String },
    /// the engine ends after this
    Failed { error: String },
}

// ---- file chooser (kvarts-filed, files.sock) --------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    #[default]
    Open,
    Save,
    Folder,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileFilter {
    pub id: String,
    pub label: String,
    /// glob patterns like "*.png", "*"
    pub patterns: Vec<String>,
    /// MIME types or prefixes like "image/*", "image/png"
    pub mimes: Vec<String>,
}

/// Optional extra choice (used by XDG Desktop Portal FileChooser: checkbox or combo)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileChoice {
    pub id: String,
    pub label: String,
    /// empty = boolean checkbox ("true"/"false"); non-empty = combo options [(id, label)]
    pub options: Vec<(String, String)>,
    pub selected: String,
}

/// Active file dialog request sent to the trusted file-picker host
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileRequest {
    pub id: u64,
    pub mode: FileMode,
    /// "file" | "image" | "video" | "audio" | "media" | "archive" | "folder"
    pub preset: String,
    pub multiple: bool,
    pub title: String,
    pub accept_label: String,
    pub start_dir: String,
    pub current_name: String,
    pub filters: Vec<FileFilter>,
    pub current_filter: String,
    pub choices: Vec<FileChoice>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    /// "dir" | "image" | "video" | "audio" | "archive" | "text" | "file"
    pub kind: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub hidden: bool,
    pub size: u64,
    /// unix seconds
    pub mtime: i64,
    pub ext: String,
    pub mime: String,
    pub icon: String,
    /// existing cached thumbnail path ("" if not yet generated)
    pub thumb: String,
    /// tags of the file, ids of ours: "red", "green", …
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// What a listing asks of its files besides the name; 0, "" and false ask for nothing
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Narrow {
    /// changed at this time or later, and before that one (unix seconds)
    pub since: i64,
    pub until: i64,
    /// bytes, both ends included; a folder has no size and is left out
    pub least: u64,
    pub most: u64,
    /// look in the whole home folder, wherever the listing is
    pub everywhere: bool,
}

impl Narrow {
    /// It leaves files out by themselves, without a name to look for
    pub fn picks(&self) -> bool {
        self.since > 0 || self.until > 0 || self.least > 0 || self.most > 0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceItem {
    pub name: String,
    pub path: String,
    pub icon: String,
    /// "xdg" | "trash" | "bookmark" | "mount" | "recent"
    pub group: String,
    pub removable: bool,
    /// UDisks2 block object path (e.g. "/org/freedesktop/UDisks2/block_devices/sdb1"), empty for non-udisks places
    pub device: String,
    #[serde(default = "default_true")]
    pub mounted: bool,
    #[serde(default)]
    pub disk_free: u64,
    #[serde(default)]
    pub disk_total: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContextApp {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// "terminal" | "editor"
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileProps {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub mime: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub symlink_target: String,
    pub size: u64,
    pub total_size: u64,
    pub item_count: u64,
    /// a folder still being counted: the same answer comes again with bigger numbers
    pub counting: bool,
    /// folders inside that could not be read, so their contents are not in the size
    pub unreadable: u64,
    /// made by the kernel (/proc, /sys): takes no space, is not counted
    pub virtual_fs: bool,
    pub mtime: i64,
    pub mode: u32,
    pub owner: String,
    pub group: String,
    pub readable: bool,
    pub writable: bool,
    pub executable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenWithApp {
    pub desktop_id: String,
    pub name: String,
    pub icon: String,
    pub is_default: bool,
    pub recommended: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KvartsPkgMeta {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileMeta {
    pub path: String,
    pub kind: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    pub mime: String,
    /// image / video dimensions
    pub width: u32,
    pub height: u32,
    /// video / audio duration in milliseconds
    pub duration_ms: u64,
    /// video / audio codec or format info
    pub codec: String,
    /// audio metadata
    pub title: String,
    pub artist: String,
    pub album: String,
    pub bitrate_kbps: u32,
    /// folder item count or archive file count
    pub item_count: u32,
    /// text file snippet or archive top-level entries
    pub lines: Vec<String>,
    /// thumbnail / cover art path if generated
    pub thumb: String,
    /// if the file is a Kvarts package archive or contains kvarts.toml
    pub kvarts_pkg: Option<KvartsPkgMeta>,
}

/// How a file looks from the outside; only what differs from "nothing known" is sent
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilePeek {
    pub path: String,
    /// a picture or a video, already turned the way it is seen
    #[serde(skip_serializing_if = "is_zero")]
    pub width: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub height: u32,
    /// a video, in milliseconds
    #[serde(skip_serializing_if = "is_zero")]
    pub duration_ms: u32,
    /// a folder: how many visible things are in it
    #[serde(skip_serializing_if = "is_zero")]
    pub count: u32,
    /// a folder: up to two pictures out of it
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pics: Vec<String>,
    /// a text: how it begins
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One entry of "Convert to": files with these extensions can become `to`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversion {
    pub from: Vec<String>,
    pub to: String,
    /// several files make one
    pub join: bool,
}

/// Clients and file-picker host -> kvarts-filed (files.sock)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum FileCommand {
    /// Register as the trusted file-picker UI host (only kvarts-slot@file-picker / "all")
    FileHost,
    /// Client asks to open a file/folder/save dialog
    PickFile {
        tag: String,
        #[serde(default)]
        mode: FileMode,
        /// preset: "file" | "image" | "video" | "audio" | "media" | "archive" | "folder"
        #[serde(default, alias = "what")]
        preset: String,
        #[serde(default)]
        multiple: bool,
        #[serde(default)]
        title: String,
        #[serde(default)]
        accept_label: String,
        #[serde(default)]
        start: String,
        #[serde(default)]
        current_name: String,
        #[serde(default)]
        filters: Vec<FileFilter>,
        #[serde(default)]
        current_filter: String,
        #[serde(default)]
        choices: Vec<FileChoice>,
    },
    /// Client cancels its pending/active request
    PickFileCancel { tag: String },
    /// Host answers the active request (only file-picker slot)
    FileAnswer {
        id: u64,
        #[serde(default)]
        paths: Vec<String>,
        state: PickState,
        #[serde(default)]
        current_filter: String,
        #[serde(default)]
        choices: std::collections::HashMap<String, String>,
    },
    /// Host requests directory listing (only file-picker / file-manager slots)
    Browse {
        seq: u64,
        dir: String,
        #[serde(default)]
        query: String,
        #[serde(default)]
        filter: Option<FileFilter>,
        #[serde(default)]
        only_dirs: bool,
        #[serde(default)]
        show_hidden: bool,
        /// "name" | "mtime" | "size" | "kind"
        #[serde(default)]
        sort: String,
        #[serde(default)]
        sort_desc: bool,
        #[serde(default = "default_true")]
        dirs_first: bool,
        #[serde(default)]
        watch: bool,
        #[serde(default)]
        recursive: bool,
        /// show archives as folders: a path may lead into one ("/x/a.zip/b"), and one that ends with an archive is
        /// its contents. Only for the manager
        #[serde(default)]
        archives: bool,
        #[serde(default)]
        narrow: Narrow,
        /// which list of this client asks: a newer request of the same one takes the place of an older
        #[serde(default)]
        pane: String,
    },
    /// Host requests sidebar places (only file-picker slot)
    Places,
    /// Host adds or removes a user bookmark (only file-picker / file-manager slots)
    Bookmark { path: String, add: bool },
    /// Host saves custom sidebar ordering of Places & bookmarks
    PlacesOrder { paths: Vec<String> },
    /// Host creates a directory inside `dir` (only file-picker slot)
    Mkdir { seq: u64, dir: String, name: String },
    /// Host inspects a single path for the preview pane (only file-picker slot)
    Inspect { seq: u64, path: String },
    /// Host requests asynchronous thumbnails for visible paths (only file-picker slot)
    Thumbs {
        seq: u64,
        paths: Vec<String>,
        /// "normal" (128px) or "large" (256px)
        #[serde(default)]
        size: String,
        #[serde(default)]
        video: bool,
        /// which list of this client asks: a newer request of the same one takes the place of an older
        #[serde(default)]
        pane: String,
    },
    /// What a view needs to draw files the way they are, for a whole folder at once: proportions, contents, first lines.
    /// Answered with several `Peek`s, the quick things first
    Peek {
        seq: u64,
        paths: Vec<String>,
        /// videos are looked at too (that starts a program per file)
        #[serde(default)]
        video: bool,
        #[serde(default)]
        pane: String,
    },
    /// Another daemon asks for a picture of one file (512 px); answered with `ThumbReady`, `thumb` = "" when there is none
    Preview { seq: u64, path: String },
    /// Another daemon, on the user's word, has something done with files; see `FileAct`. `OpResult` says it was heard
    Act { seq: u64, what: FileAct, paths: Vec<String> },
    /// The shelf. Its commands need the package permission "shelf"; `Shelf` tells what is on it, now and on every change
    ShelfWatch,
    /// Files by path or `file://` address, or else a text or a link; `show`: open the shelf too
    ShelfAdd {
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        text: String,
        #[serde(default)]
        show: bool,
    },
    ShelfRemove {
        ids: Vec<u64>,
        /// a shelf left empty stays open, so that the removal can be taken back there
        #[serde(default)]
        stay: bool,
    },
    /// bring back what the last `shelf_remove` took off, for up to 30 seconds
    ShelfUndo,
    ShelfPin { ids: Vec<u64>, pinned: bool },
    ShelfAct { ids: Vec<u64>, what: FileAct },
    /// `open`: none = the other way round; `output` with `x`, `y`: the pointer it should come to
    ShelfShow {
        #[serde(default)]
        open: Option<bool>,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
        #[serde(default)]
        output: String,
    },
    /// The user has moved, folded or closed it
    ShelfPlace { view: ShelfView },
    /// Host checks whether a target path already exists (for Save overwrite prompt)
    Stat { seq: u64, path: String },
    /// Register as the trusted file-manager UI host (only kvarts-slot@file-manager / "all")
    ManagerHost,
    /// Any client asks to open a file-manager window at `paths` (or highlight `paths` if `select`)
    OpenManager {
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        select: bool,
    },
    /// Host registers or updates an inotify watch for `key` (`dir == ""` removes the watch)
    Watch { key: String, dir: String },
    /// Manager opens a file with its default application
    OpenFile {
        seq: u64,
        path: String,
        /// show it among the files opened lately
        #[serde(default)]
        recent: bool,
    },
    /// Manager puts a tag on these files or takes it off
    SetTag { seq: u64, paths: Vec<String>, tag: String, on: bool },
    /// Manager forgets which files were opened lately
    ClearRecent { seq: u64 },
    /// Manager opens a terminal in `dir`
    OpenTerminal { dir: String },
    /// Manager renames a file or directory inside its parent
    Rename { seq: u64, path: String, new_name: String },
    /// Manager moves paths to the FreeDesktop Trash
    Trash { seq: u64, paths: Vec<String> },
    /// Manager restores items from the FreeDesktop Trash: full paths (every disk has its own), or names in the home one
    RestoreTrash { seq: u64, names: Vec<String> },
    /// Manager permanently empties the FreeDesktop Trash
    EmptyTrash { seq: u64 },
    /// Manager permanently deletes paths
    Delete { seq: u64, paths: Vec<String> },
    /// Manager starts a background copy or move job (`op`: "copy" | "move")
    CopyMove {
        job_id: String,
        op: String,
        sources: Vec<String>,
        dest_dir: String,
    },
    /// Manager cancels a running job
    JobCancel { job_id: String },
    /// Manager pauses a running job
    JobPause { job_id: String },
    /// Manager resumes a paused job
    JobResume { job_id: String },
    /// Manager answers a conflict prompt (`action`: "overwrite" | "skip" | "rename" | "cancel")
    JobResolve {
        job_id: String,
        action: String,
        #[serde(default)]
        apply_all: bool,
        #[serde(default)]
        new_name: String,
    },
    /// Manager stores copied/cut paths (`op`: "copy" | "cut" | "") and syncs Wayland clipboard
    ClipboardSet { op: String, paths: Vec<String> },
    /// Manager queries current file clipboard state
    ClipboardGet,
    /// Host queries free/total disk space for `path`
    DiskFree { seq: u64, path: String },
    /// Manager queries detailed properties (including recursive folder size & permissions)
    Props { seq: u64, path: String },
    /// Manager closed the properties: stop counting the folder size asked for with this `seq`
    PropsStop { seq: u64 },
    /// Manager changes Unix mode bits of a file or directory
    Chmod { seq: u64, path: String, mode: u32 },
    /// Manager lists applications capable of opening `path`
    OpenWithList { seq: u64, path: String },
    /// Manager opens `path` with a specific `.desktop` id (optionally setting it as default)
    OpenWith {
        seq: u64,
        path: String,
        desktop_id: String,
        #[serde(default)]
        set_default: bool,
    },
    /// Manager undoes the last reversible file operation
    Undo { seq: u64 },
    /// Manager redoes the last undone file operation
    Redo { seq: u64 },
    /// Manager mounts a UDisks2 block device
    Mount { seq: u64, device: String },
    /// Manager unmounts (and optionally ejects) a UDisks2 block device
    Unmount {
        seq: u64,
        device: String,
        #[serde(default)]
        eject: bool,
    },
    /// Manager creates an empty file inside `dir`
    Touch { seq: u64, dir: String, name: String },
    /// Manager batch-renames `paths` using find/replace or template: `{n}` number, `{name}` old name without its
    /// extension, `{date}` day it was changed. `dry`: only say the names (`FileEvent::BatchNames`)
    BatchRename {
        seq: u64,
        paths: Vec<String>,
        #[serde(default)]
        find: String,
        #[serde(default)]
        replace: String,
        #[serde(default)]
        template: String,
        /// the first number, and how many digits it has at least
        #[serde(default = "one")]
        start: u64,
        #[serde(default)]
        digits: usize,
        #[serde(default)]
        dry: bool,
    },
    /// Manager copies plain text (e.g. file paths) to the Wayland clipboard
    CopyText { text: String },
    /// Manager duplicates selected files/folders in place with unique names
    Duplicate { seq: u64, paths: Vec<String> },
    /// Manager creates a symbolic link to `target` inside `dest_dir`
    MakeLink { seq: u64, target: String, dest_dir: String },
    /// Manager queries installed context apps (VS Code, VSCodium, Cursor, Zed, etc.)
    ContextApps { seq: u64 },
    /// Manager launches a detected context app (`app_id`) for `path`
    OpenInApp { seq: u64, app_id: String, path: String },
    /// Manager extracts an archive as a background job with progress/speed/pause/cancel
    ExtractJob {
        job_id: String,
        path: String,
        dest_dir: String,
        #[serde(default = "default_true")]
        into_subdir: bool,
    },
    /// Manager compresses paths as a background job (`format`: one of `Formats.pack`)
    CompressJob {
        job_id: String,
        paths: Vec<String>,
        dest_path: String,
        #[serde(default)]
        format: String,
    },
    /// Manager makes files of another kind out of `paths` in `dest_dir` (`to`: one of `Formats.convert`)
    ConvertJob { job_id: String, paths: Vec<String>, to: String, dest_dir: String },
    /// Manager answers `ArchiveLocked`; an empty password gives up. What was waiting for it is repeated.
    /// The password is kept in memory until the end of the session
    ArchivePassword { path: String, password: String },
    /// Host lists immediate subdirectories of `dir` for breadcrumb dropdown navigation
    ListSubdirs { seq: u64, dir: String },
    /// Manager computes SHA-256 and MD5 checksums for `path`
    FileHash { seq: u64, path: String },
}

/// kvarts-filed -> clients / host (files.sock)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FileEvent {
    Snapshot {},
    /// Only to those who sent `ShelfWatch`; `items` newest first
    Shelf { items: Vec<ShelfItem>, view: ShelfView },
    /// Only to the one who added: something was not put on the shelf, and why
    ShelfRefused { error: String },
    /// Only to host: the active request to show (None = close window)
    FileRequest { request: Option<FileRequest> },
    /// Only to the asking client: final answer
    FilePicked {
        tag: String,
        path: String,
        #[serde(default)]
        paths: Vec<String>,
        state: PickState,
        #[serde(default)]
        current_filter: String,
        #[serde(default)]
        choices: std::collections::HashMap<String, String>,
    },
    /// Only to host: directory listing response
    DirListing {
        seq: u64,
        dir: String,
        /// the path asked for was a file: `dir` is its folder, this is the file
        #[serde(default, skip_serializing_if = "String::is_empty")]
        select: String,
        entries: Vec<FileEntry>,
        total: usize,
        truncated: bool,
        /// a long search still goes on: the whole list comes later under the same `seq`
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        partial: bool,
        error: String,
        #[serde(default)]
        protected: bool,
        /// `dir` is in this archive; its files can be opened and taken out, not changed
        #[serde(default, skip_serializing_if = "String::is_empty")]
        archive: String,
        /// the folder the outermost archive lies in
        #[serde(default, skip_serializing_if = "String::is_empty")]
        beside: String,
    },
    /// Only to file-manager host, once: what can be done with which files, by extension
    Formats {
        /// archives a double click looks into
        enter: Vec<String>,
        /// other files with an archive inside: they have programs of their own, the menu offers to look inside
        inside: Vec<String>,
        pack: Vec<String>,
        convert: Vec<Conversion>,
    },
    /// Only to file-manager host: this archive needs a password (`wrong`: not the one given)
    ArchiveLocked { path: String, wrong: bool },
    /// Only to host: currently watched directory changed on disk
    DirChanged { dir: String },
    /// Only to host: places list
    Places { items: Vec<PlaceItem> },
    /// Only to host: mkdir result
    MkdirResult { seq: u64, ok: bool, path: String, error: String },
    /// Only to host: preview metadata
    Meta { seq: u64, meta: Box<FileMeta> },
    /// Only to host: one thumbnail finished generating
    ThumbReady { seq: u64, path: String, thumb: String },
    /// Only to host: a part of the answer to `FileCommand::Peek`
    Peek { seq: u64, items: Vec<FilePeek> },
    /// Only to host: existence check for save confirmation
    StatResult { seq: u64, path: String, exists: bool, is_dir: bool, writable_parent: bool },
    /// Only to file-manager host: open a window/tabs for these paths
    ManagerOpen {
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        select: bool,
    },
    /// Only to file-manager host: result of Rename / Trash / RestoreTrash / EmptyTrash / Delete / OpenFile
    OpResult { seq: u64, ok: bool, path: String, error: String },
    /// Only to file-manager host: the names a batch rename would give, in the order asked, and why it would not work
    BatchNames { seq: u64, names: Vec<String>, error: String },
    /// Only to file-manager host: progress or completion of a background job (copy/move/extract/compress)
    JobProgress {
        job_id: String,
        op: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        dest_dir: String,
        current: String,
        done_files: u64,
        total_files: u64,
        done_bytes: u64,
        total_bytes: u64,
        #[serde(default)]
        speed_bps: u64,
        #[serde(default)]
        eta_secs: u64,
        /// "scanning" | "running" | "paused" | "done" | "cancelled" | "error"
        state: String,
        error: String,
    },
    /// Only to file-manager host: name collision during CopyMove or ExtractJob. "overwrite" joins two folders;
    /// a file and a folder cannot replace each other
    JobConflict {
        job_id: String,
        src: String,
        dst: String,
        #[serde(default)]
        src_is_dir: bool,
        dst_is_dir: bool,
        #[serde(default)]
        src_size: u64,
        #[serde(default)]
        src_mtime: i64,
        #[serde(default)]
        dst_size: u64,
        #[serde(default)]
        dst_mtime: i64,
    },
    /// Only to file-manager host: current copied/cut file paths
    ClipboardState {
        op: String,
        paths: Vec<String>,
    },
    /// Only to host: free and total bytes on filesystem containing `path`
    DiskFreeResult {
        seq: u64,
        path: String,
        free: u64,
        total: u64,
    },
    /// Only to file-manager host: detailed file/folder properties
    PropsResult {
        seq: u64,
        props: Box<FileProps>,
        error: String,
    },
    /// Only to file-manager host: available applications for Open With
    OpenWithApps {
        seq: u64,
        path: String,
        mime: String,
        apps: Vec<OpenWithApp>,
    },
    /// Only to file-manager host: current Undo/Redo stack availability
    UndoState {
        can_undo: bool,
        undo_label: String,
        can_redo: bool,
        redo_label: String,
    },
    /// Only to file-manager host: installed context apps (editors, IDEs)
    ContextAppsResult { seq: u64, apps: Vec<ContextApp> },
    /// Only to host: immediate subdirectories of `dir` for breadcrumb dropdown
    SubdirsResult { seq: u64, dir: String, subdirs: Vec<String> },
    /// Only to file-manager host: computed file checksums
    FileHashResult { seq: u64, path: String, sha256: String, md5: String, error: String },
}

// ---- menus of programs ------------------------------------------------------

/// one row of a program's menu. The program keeps what the row does; the shell only learns how it looks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuRow {
    /// chosen by the program, comes back in `MenuEvent::Activate`; 0 = cannot be chosen
    pub id: u32,
    pub text: String,
    /// the key combination, as the program writes it
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shortcut: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sep: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heading: bool,
    /// a name from the icon theme
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// can be switched on and off: an empty box while it is not `checked`
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub checkable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub submenu: Vec<MenuRow>,
    /// not a submenu: the rows of `submenu` stand side by side in this one, as buttons
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub strip: bool,
    /// has a submenu that the program fills when it is opened (`MenuEvent::Expand`)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lazy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuKey { Up, Down, Left, Right, Home, End, Enter, Escape }

/// menu.sock (kvarts-wmd). A program opens one connection per menu; closing it closes the menu.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum MenuCommand {
    /// program: show this menu. `x`, `y`, `w`, `h`: what it belongs to, counted from the pointer (all 0: the pointer)
    Open { #[serde(default)] x: i32, #[serde(default)] y: i32, #[serde(default)] w: i32, #[serde(default)] h: i32, rows: Vec<MenuRow> },
    /// program: a key pressed while the menu is up (the program keeps the keyboard)
    Key { key: MenuKey },
    /// program: what the submenu of the `lazy` row `id` holds
    Rows { id: u32, rows: Vec<MenuRow> },
    /// program: take it away
    Close,
    /// the desktop's process: this connection draws the menus
    Host,
    /// host: the menu is on the screen
    Shown { menu: u64 },
    /// host: this row was chosen
    Pick { menu: u64, id: u32 },
    /// host: this `lazy` row is being unfolded
    Expand { menu: u64, id: u32 },
    /// host: closed without a choice
    Dismissed { menu: u64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MenuEvent {
    /// the first line of every connection
    Hello,
    /// to the program: the menu is up. Until this comes the program may show its own instead
    Shown,
    /// to the program: do what this row does; the menu is gone
    Activate { id: u32 },
    /// to the program: open the submenu of this row and answer with `Rows`
    Expand { id: u32 },
    /// to the program: gone without a choice, or never shown
    Closed,
    /// to the host: draw this. `x`, `y` are on the screen `output`
    Show { menu: u64, output: String, x: i32, y: i32, w: i32, h: i32, rows: Vec<MenuRow> },
    /// to the host: the answer to `Expand`
    Rows { menu: u64, id: u32, rows: Vec<MenuRow> },
    /// to the host
    Press { menu: u64, key: MenuKey },
    /// to the host
    Hide { menu: u64 },
}
