# Customising Kvarts

Everything visible is a setting (Kvarts Settings) — and what is not a setting is a file you can replace.

## The taskbar

* **Settings → Taskbar**: edge, type (dynamic / island / full / attached), auto-hide, size, rounding, order and
  choice of parts (`dock.layout`), animations …
* **Your own parts** are packages (`packages/panel-parts/README.md`): a folder `~/.local/share/kvarts/panel-parts/<id>/` with
  `kvarts.toml` (`slot = "panel-part"`), `Main.qml` and optionally `settings.toml` (its options appear on the
  Taskbar page while the part is in the layout). Any name in `panels.kvarts.layout` that is not built in
  (`menu tasks tray player layout status clock | spacer`) is looked up among the installed panel-part packages;
  `volume` is the volume applet; `note` ships as an example (`menu,|,tasks,spacer,note,clock`); `proxy` is the proxy indicator (see "The system proxy" below).
  *Deprecated:* if no such package exists, the name is loaded from `~/.config/kvarts/parts/<name>.qml`
  (`weather` → `weather.qml`). Such a file is a part without a manifest; move it into a package:

  ```qml
  import QtQuick
  Item {
      property var bar            // the taskbar window: bar.slot, bar.vertical, bar.iconSize …
      implicitWidth: label.implicitWidth + 24; implicitHeight: bar ? bar.slot : 48
      Text { id: label; anchors.centerIn: parent; text: "☀ 12°"; color: "#f2f2f4" }
  }
  ```
  To use the theme, import the Kvarts API: `import Kvarts 1.0` → `Theme.inkBright`, `Config.get("key", fallback)`.
* **Something entirely different.** The shell is plain QML (`shell/kvarts/`, symlinked to `~/.config/quickshell/kvarts`).
  Replace `modules/Dock.qml` — or add your own bar module in `shell.qml` — and keep the Kvarts API (`Windows`, `Config`, `Theme`).
  Window list, config and notifications stay available to any module. The shell is one `shell.qml` that
  starts a different part per process (see "The shell is several processes" below): add a module to the slot that fits.
* **Themes**: colours, fonts, rounding, border width — `~/.config/kvarts/themes/*.toml`.

## Pinned apps and the icon menu

Pinned apps are no longer a setting. They live in `~/.config/kvarts/profiles/<profile>/pinned-apps` (one desktop-file id per
line, `#` comments allowed; the file is watched, so hand edits apply at once). You normally never touch it:

- right-click an icon → **Pin to taskbar** / **Unpin from taskbar**;
- drop a `.desktop` file (from the file manager, an app list…) on the bar to pin that app.

The right-click menu shows, in order: the app's own actions from its `.desktop` file (`Actions=` — new
window, private window, …), *New window / Launch*, pin / unpin, then *Close* (all windows of the app) and
*Kill process* (SIGKILL; switch it off with `dock.menu_kill` in Settings → Taskbar). The menu is
`shell/qml/Kvarts/Controls/TaskMenu.qml`; its strings are translated like all others (`docs/LOCALIZATION.md`).

## Window snapping

Settings → Windows → Window snapping. Dragging a window to a side edge gives half the screen, to a corner a quarter, to
the top edge the whole screen. **Super + arrows** go the same ways step by step, with the same preview: Up twice is the
whole screen, Left then Up a quarter, the opposite arrow brings back the old size, Down from the bottom minimizes.
Holding an arrow is one step. The preview is a package (slot `snap`).

## Mouse buttons as shortcuts

Settings → Shortcuts: "+ Key or button" also takes a mouse button or a wheel step held with **Super** or **Alt**,
for any action on the page, commands included. Defaults: **Super + left** drags the window, **Super + right** its
size, **Super + middle** closes, **Super + wheel** maximizes and restores, **Super + button 4** keeps it above.
A window action goes to the window under the pointer and never to the panel or the desktop. That holds for **keys
with Super** too (Super+X closes what the pointer is on, not the focused window); keys without it (Alt+F4) act on the
focused window.

The buttons are bound by a KWin effect (`kwin/mouse`); `kvarts-wmd` writes its list to
`$XDG_RUNTIME_DIR/kvarts/mousebinds`. The effect is built by `install.sh` and again before KWin starts after an
update; if it does not build, Super + left/right keep moving and resizing with KWin's own bindings. Those are
switched off while a Kvarts session runs (`kwinrc [MouseBindings]`, shared with Plasma). 

**Title bar clicks** are chips on the same actions: while recording, press the **middle** or **right** button or turn
the wheel without Super or Alt. These are KWin's own bindings, so they take only what KWin can do on a title bar
(close, minimize, maximize, raise, lower, the window menu; on the wheel opacity, desktops, maximize, raise/lower).
The left button stays KWin's.

## Every key in one place

Settings → Shortcuts also lists what no manifest names: every action of the running programs that holds a key
(KWin, its scripts, Spectacle, a terminal …), a section per program, read from KGlobalAccel when the window
opens. A choice is stored as `keys.sys.<component>.<action>` and applied by `kvarts-wmd` like the others; the
keys the action had before are given back to the Plasma session. Programs that are not running (and Plasma's
own, which do not run in Kvarts) are not listed: their keys do nothing.

## Other taskbar options added

- `dock.stack_icons` — several windows of one app show a stack of icons (like Windows).
- `dock.divider_inset` — 0 (default) makes dividers span the whole bar height.
- `menus.animation` / `menus.duration` — open animation of every drop-down menu (none / fade / grow / slide).
- Drop-down menus close when the focused window changes.

## Taskbar icon spacing and magnification

`dock.icon_gap` (Taskbar → "Space between icons") adds width to every icon's cell. Magnified icons (`dock.magnify`) lift
off the bar and are drawn over its edge; the layer surface reserves a little extra room for that.

## Global theme

A theme (`themes/*.toml`, `~/.config/kvarts/themes/`) is a *global* theme, like in KDE: besides
`[colors]`, `[fonts]` and `[shape]` it may carry a `[settings]` table that gives any setting its
default, e.g. `[settings.wm] deco_style = "macos"`, `[settings.look] icons = "breeze"`,
`[settings.shell] panel = "classic"`, `[settings.anim] menu = "pop"`. "Save as theme" stores the
whole current look (frame, panel, icons, animations…), not only the colours. What the user
sets on a page always wins; "reset" returns to the theme's value. configd re-runs `apply` commands
whenever their rendered text changes, so switching theme re-applies frames, icons, colours.
`{palette.<token>}` in an `apply` command is the resolved theme colour.

A theme can build on another one and list only what differs:

```toml
[theme]
id = "kvarts-teal"
name = "Kvarts, teal accent"
extends = "kvarts"

[colors]
accent = "#74b3ad"
```

Colours, fonts, shape, `[settings]` and `variant` it does not set come from `kvarts` (which may
itself extend another theme).

### Colours from the wallpaper

Settings → Colours & fonts → **From the wallpaper** (`theme.wallpaper`: `off`, `accent`, `all`; a theme may set it in its
`[settings]`). The wallpaper's vivid colour becomes the accent; with `all` the surfaces and the text take its hue too, as much
as `theme.wallpaper_strength` (0–100) says. The layers are: theme → wallpaper → the user's own `theme.colors.*`. Brightness
is kept, so contrast stays that of the theme; `red`, `gold`, `green`, `teal`, `blue`, `violet` are never changed.
`theme.wallpaper_monitor` is the connector whose picture counts; empty = the first monitor whose picture can be read (JPEG,
PNG, WebP, BMP). A slideshow is followed: the shell writes the picture it shows to
`$XDG_RUNTIME_DIR/kvarts/wallpaper/<connector>`. A picture without colour, or one that cannot be read, leaves the theme as it is.

In the code there is one implementation, `kvarts_config::palette`; widgets reach the same one through
`kvarts-cutout palette <picture>`.

## Profiles and monitors

The profile picker at the top of the Settings sidebar switches between sets of settings
(`~/.config/kvarts/profiles/<name>/`): **+** makes a new profile as a copy of the current one,
**×** deletes the current one (press twice; `default` stays). Pages with settings that may differ
per monitor (the taskbar) show **All monitors / <monitor>** under the title: pick a monitor to give
it its own values; ↺ on a row returns that monitor to the profile's value.

## Switching the look

**Meta+Ctrl+T** (or `kvarts-ctl popup looks`) shows cards over the dimmed screen, on two tabs. **Desktop**: the
presets saved in the widget editor (widgets, wallpaper, depth, parallax), for the current monitor or all of them.
**Profile**: the settings profiles, with everything they hold. Arrows choose, Tab changes the tab, Enter or a click
applies, Esc leaves. Size, slant, dimming and the switcher package are on **Settings → Look → Look switcher**;
the picture of a profile's card is there too, and that of a preset's card is a button on it in the widget editor.

## The system proxy

**Settings → Connections → Proxy** sets one proxy (HTTP, HTTPS, SOCKS5, with a login) for the whole session. Each profile has its own.
`kvarts-netd` is the only thing that writes it: the session environment (programs started from now on), `environment.d` (next
login), GNOME (gsettings), KDE (`kioslaverc`), and, if you ask, git, npm and pip. What it wrote is remembered in
`~/.local/state/kvarts/proxy-applied.toml`; switching the proxy off puts back exactly that and leaves your own values alone.

* **Terminals that are already open:** press *Install terminal integration* once (or `kvarts-ctl proxy install-shell`). It adds one
  line marked `# kvarts-proxy` to `~/.bashrc` / `~/.zshrc` and a file `~/.config/fish/conf.d/kvarts-proxy.fish`; before every prompt
  the shell then reads `$XDG_RUNTIME_DIR/kvarts/proxy.env` when it changed. To remove it, delete that line or file.
* **Command line:** `kvarts-ctl proxy status | on | off | check | profile NAME | exec CMD…` (`exec` runs one command with the proxy).
* **Indicator in the taskbar:** it is not in the default layout. Add `proxy` to the layout (Settings → Taskbar → Layout, key
  `panels.kvarts.layout`), e.g. `menu,|,tasks,spacer,player,|,tray,layout,volume,status,proxy,|,clock`. Click switches the proxy on or
  off, middle click checks it, right click opens the Settings page.
* **Check** (Settings, indicator or `kvarts-ctl proxy check`) shows the address seen through the proxy. When a proxy that is on stops
  answering you get a notification "Proxy not reachable".
* Limits: the password is visible to your own programs (environment); a program that ignores proxies is not helped; npm has no SOCKS;
  pip needs PySocks for SOCKS. Details: `docs/ARCHITECTURE.md`, section 13.

## Rices

A rice is a whole look in one folder. `docs/RICE-GUIDE.md` says how to write one, keep the look you have as one, and give it
to others.

## Everything is a package

Window frames, the panel, notification popups, the launcher and animations are **packages** — folders
with a `kvarts.toml` manifest and QML (see `packages/README.md` and the README of each kind). Settings shows them
as galleries with previews: pick one, **Install from file…** (folder or archive), × removes your own.
Kvarts' own packages live in `packages/` (linked as `~/.local/share/kvarts/builtin`), yours in
`~/.local/share/kvarts/<kind>/`. The shell (`shell.qml`) only hosts them: configd publishes the
chosen package files as `pkg.panel`, `pkg.notifications`, `pkg.launcher`, `pkg.fx.<event>`, and
`PackageHost` loads them. What is chosen is a setting `slot.<slot>` (`slot.panel`, `slot.launcher`, `slot.notifications`,
`slot.decoration`; `slot.panel` can differ per monitor); the list of slots and the default package of each is `slots.toml`.
A package whose `api` is not supported, whose manifest is broken or that is missing is not used: the slot's default package
is, and `slots.<slot>` in the config snapshot says which package was replaced and why. Packages talk to the
shell through `import Kvarts 1.0` (Windows, Apps, Config, Theme, Anim, Shell, Notifications, Keyboard, Session, Tray, Audio, Media, Power, Network) and reuse
widgets from `import Kvarts.Controls 1.0` (`shell/qml/`). A package may ship a `settings.toml` that adds its own page to Settings.
It may also declare keyboard actions: a field `kind = "shortcut"`, `shortcut = "kvarts/<kind>.<id>.<name>"` in a section that
`extends = "shortcuts"` (the user picks the keys in Settings; other names are dropped). The package hears them by name:

```qml
import Kvarts 1.0
KeyAction { name: "panels.mybar.next"; screen: win.screen; onTriggered: output => win.nextGroup() }
```
The action exists only while the package is in use.

## The shell is several processes

Each UI slot runs as its own Quickshell process, `kvarts-slot@<slot>.service` (a systemd user template unit, started by
`kvarts-session.target`): `panel` (the panels of all monitors), `launcher`, `notifications` and `wallpaper`. They all run
`shell/kvarts/shell.qml`; the environment variable `KVARTS_SLOT` says which part a process builds (a comma list such as
`KVARTS_SLOT=panel,wallpaper` puts several in one process, `all` builds everything, as the shell did before). A package that
hangs or crashes takes down only its slot.

* Logs: `journalctl --user -u kvarts-slot@panel`. Restart one: `systemctl --user restart kvarts-slot@panel`
  (choosing another package in Settings does this by itself; the other slots keep running).
* State shared between slots (is the launcher open?) lives in the `kvarts-shelld` daemon; packages keep using
  `Shell.isOpen("launcher")` and `Shell.toggle("launcher")`.
* **The launcher from a terminal or a key binding**: `kvarts-ctl launcher [toggle|open|close]`. It replaces
  `quickshell -c kvarts ipc call ui launcher`, which no longer exists: with several processes there is no single shell to
  call. Meta+Space and Alt+F1 are handled by `kvarts-shelld` (they arrive from `kvarts-wmd`).
* **Failures**: a slot that dies 4 times in a minute, a package whose QML does not load, or a slot whose main thread hangs
  (no heartbeat for 12 s, twice in 10 minutes) gets its package *disabled*: the default package runs instead and a notification
  says "Package X disabled: why" with **Details** (opens Settings on that slot's page) and **Enable again**. The list is
  `~/.local/state/kvarts/disabled.toml`; Settings shows "Using the default: X was disabled — why" with the same button
  under the gallery. A runtime error in a binding or a handler is only logged (the package keeps running); a QML syntax error,
  a missing import, a crash and a hang are what disables it. A default package that fails is not disabled (there is nothing
  to fall back to): you get a notification and the journal has the reason.
* Developing: `scripts/kvarts-dev` starts the whole session nested with one process per slot.

## Look pages (Settings → Look)

Rices · Look switcher · Colours & fonts · Wallpaper · Window frames · Application style ·
Icons & cursors · Animations · Snow; system sounds are under Devices → Sound. Icon, cursor and sound themes and KDE colour schemes are
galleries (icon samples, real cursor images, ▶ to hear a sound theme) with install/remove.
`scripts/kvarts-look` applies them (kdeglobals, kcminputrc, GTK settings.ini/gtk.css, gsettings,
XCURSOR env, KGlobalSettings notify); Application style also sets app fonts, Kvantum, menu icons,
toolbar style, single click and the GTK accent colour. notifyd plays `message-new-instant`
(or the app's `sound-name`) when sounds are on.
With the GTK theme "Default", windows and message boxes of GTK 3 and GTK 4 programs get the Kvarts look from `gtk/*.css`:
a marked block in the user's `gtk.css`, in the colours of the colour scheme. Any other GTK theme keeps its own look.

## Window decorations

Pick a frame package (Kvarts, macOS, Windows, GNOME, Minimal, Retro, Breeze, No frame) or an
installed KDE Store Aurorae theme. Its layout (buttons per side, sizes, title) is in the package's
`kvarts.toml` `[frame]`, its look in `Frame.qml` + `Button.qml` — change a style by editing those
(`packages/decorations/README.md`). The only knob in Settings is the corner rounding (−1 = as the
style says, or the global theme's). `scripts/kvarts-wmdeco` generates the KWin decoration; "No frame"
is a KWin window rule (`kvarts-noborder` in kwinrulesrc, KWin 6.8 format `[General] Order` +
`decorationpolicy`). Never point kwinrc at a decoration id that does not exist: KWin crashes.

## Animations

`Anim` (`import Kvarts`) is the one place for timing: `Anim.ms(220)` scales any built-in duration by the
user's multiplier (0 = off), `Fx` plays the effect package chosen for an event (`anim.menu`,
`anim.launcher`, `anim.notify`, each with `_ms` and `_curve`) both ways — menus, notifications and
the launcher now animate out too. Window animations are KWin effects (`scripts/kvarts-kwinfx`:
open/close, minimise, desktop switch, popups, maximise, wobbly, glass while dragging and while resizing; multiplier → AnimationDurationFactor).
A global theme sets any of these under `[settings.anim]`.

## Mouse binds

Settings → Mouse & touchpad → "Window actions with the mouse" is a list of `trigger=action` pairs you can add to and
delete from. KWin's native window actions accept a single Super *or* Alt as the modifier (plus buttons 1–3, the wheel,
and the title bar); arbitrary modifier combinations are not available without patching KWin.
