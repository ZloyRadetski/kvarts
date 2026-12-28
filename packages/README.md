# Kvarts packages

Everything you can swap in Kvarts is a package: a folder with a `kvarts.toml` manifest and the files of its kind.
Settings shows each kind as a gallery; **Install from file…** takes a folder or an archive
(`.tar.*`, `.zip`, … — anything `bsdtar` opens), the × on a card removes a package you installed.

| kind            | your folder                                   | Settings page                      | payload                         |
|-----------------|-----------------------------------------------|------------------------------------|---------------------------------|
| `decorations`   | `~/.local/share/kvarts/decorations/<id>/`     | Look → Window decorations          | `Frame.qml`, `Button.qml`       |
| `panels`        | `~/.local/share/kvarts/panels/<id>/`          | Desktop → Taskbar                  | `Main.qml`                      |
| `panel-parts`   | `~/.local/share/kvarts/panel-parts/<id>/`     | Desktop → Taskbar (its options)    | `Main.qml` (see `panel-parts/`) |
| `notifications` | `~/.local/share/kvarts/notifications/<id>/`   | Desktop → Notifications            | `Main.qml`                      |
| `launchers`     | `~/.local/share/kvarts/launchers/<id>/`       | Desktop → App launcher             | `Main.qml`                      |
| `animations`    | `~/.local/share/kvarts/animations/<id>/`      | Look → Animations                  | `Effect.qml`                    |
| `widgets`       | `~/.local/share/kvarts/widgets/<id>/`         | Desktop → the widget editor        | `Main.qml` (see `docs/WIDGETS.md`) |
| `look-switchers` | `~/.local/share/kvarts/look-switchers/<id>/` | Desktop → Look switcher            | `Main.qml` (see below)          |
| `color-pickers` | `~/.local/share/kvarts/color-pickers/<id>/`   | Look → Colour picker               | `Main.qml` (see below)          |
| `weather`       | `~/.local/share/kvarts/weather/<id>/`         | Look → Snow                        | `[weather]` in `kvarts.toml`, PNGs (see `weather/`) |

`kvarts.toml` (every kind):

```toml
id = "my-panel"            # the folder it is installed as; defaults to the folder name
version = "1.0.0"
api = 1                    # the Kvarts API it was written for
slot = "panel"             # decoration | panel | panel-part | notifications | launcher | animation | widget | color-picker | looks
name = "My panel"          # English; translations go to i18n/<lang>.po (docs/LOCALIZATION.md)
description = "One line shown under the name"
author = "you"
source = "https://…"       # optional: where it comes from
permissions = []           # optional: windows.read windows.control shortcuts.read notifications.read media audio
                           #   power network session files.home exec net.internet (shown, not enforced yet)
```

The slots, their folders and default packages are listed in `slots.toml` at the root of the repository. Settings
writes the choice to `slot.<slot>` (`slot.panel`, `slot.launcher`, `slot.notifications`, `slot.decoration`; animations
per event as `anim.<event>`). configd resolves it to the package's file, and when the package cannot run it uses the
slot's default one (`slots.<slot>.reason` says why).

A package Kvarts cannot run — written for a newer API, made for another slot, or with a broken
manifest — is refused on install. If one you already have stops running (you edited it, Kvarts was
updated), it stays in the gallery marked ⚠ and the built-in package of the same slot is used instead.

Older packages with a `meta.toml` count as API 0 and no longer run: they used `import qs.services` /
`qs.modules`, which are now `import Kvarts 1.0` / `import Kvarts.Controls 1.0`. Rename the file to
`kvarts.toml`, add `api = 1` and `slot`, and change those two imports (`Wm` → `Windows`, `Pins` → `Apps`
with `Apps.pinned`, `Notifs` → `Notifications`, `UiState` → `Shell`).

Optional: `preview.svg` / `preview.png` (the card picture, about 240×124), and `settings.toml` —
a settings manifest (same format as `settings/*.toml`) that adds your package's own page to Settings.
Read your options in QML with `Config.get("mypanel.size", 40)`.

A package that is another look of an existing one does not repeat its settings: `settings_from = "kvarts"` in
`kvarts.toml` names the package of the same kind whose settings it uses. They are shown for both, and the user's
choices stay when they switch between the two.

A panel on glass that repaints what lies on it when the glass turns light over something bright (`flip` of
`[material.panel]`) says `turns_light = true`. The shared `Taskbar` does that by itself; a panel of your own gives its
window a `GlassTone` and takes its colours through it. Without the key the glass of the panel stays dark.

A user package with the same id as a built-in one replaces it. The built-ins in this folder are the
best examples: copy one, change `id`, edit.

Other things Settings installs into the usual places: icon and cursor themes (`~/.local/share/icons`),
sound themes (`~/.local/share/sounds`), KDE colour schemes (`~/.local/share/color-schemes`),
KDE Store window decorations (Aurorae, `~/.local/share/aurorae/themes`), KWin effects
(`~/.local/share/kwin/effects`), GTK themes (`~/.local/share/themes`), Kvantum themes (`~/.config/Kvantum`),
global themes (`~/.config/kvarts/themes/*.toml`), wallpapers (`~/.local/share/wallpapers`: pictures or
KDE wallpaper packages; the built-in ones are in `wallpapers/` here).

## Colour picker looks (`color-pickers`)

The system colour picker is one window, opened by Settings and by widgets. A package draws only the **body** of
that window. The window itself keeps the header (drag, ×), Escape, before/after, **Cancel** and **OK**, and so do
the daemon protocol, live preview and the recent colours: a look cannot break any of them. The three built-ins
(`color-pickers/kvarts` square, `wheel`, `palette`) are the examples; copy one, change `id`, edit.

`Main.qml` is an `Item` (not a window) with `property var picker` and an `implicitHeight`. The window sets its
`width`; `property real preferredWidth` asks for another one (200…640). A root that does not load, is not an
`Item` or has no height is replaced by the built-in square, the package is disabled and the user is told.

```qml
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

Column {
    property var picker
    spacing: 8
    PickerStrip { width: parent.width; picker: parent.picker; channel: "hue" }
    PickerStrip { width: parent.width; picker: parent.picker; channel: "value" }
    PickerValue { width: parent.width; picker: parent.picker }
}
```

`picker` (`ColorModel`), read:

| property | |
|---|---|
| `hue` (0…360), `saturation`, `value`, `opacityValue` (0…1) | the colour now |
| `color`, `hex`, `text` | to paint with; `#rrggbb` / `#rrggbbaa`; in the chosen notation |
| `original` | the colour before, `""` = none |
| `alpha` | the asker allows transparency: show a control for it only then |
| `notation`, `formats` | the notation shown and those the user left on |
| `eyedropper`, `picking` | show the eyedropper button; it is waiting for a click |
| `swatches` | `[{title, colors}]`: theme or the asker's palette, the user's own, recent — already filtered by the settings |
| `size` | `"small"`, `"medium"` or `"large"` (Settings): scale with it |

Call: while the mouse drags `setHue(deg)`, `setValue(v)`, `setAlpha(a)`, `setSaturationValue(s, v)` or
`setHueSaturation(deg, s)`, then `commit()` on release, `cancel()` when the drag is taken away.
`choose("#rrggbb")` takes a ready colour, `enter(text)` any typed notation (`false` if it is none);
`revert()`, `setFormat(f)`, `nextFormat()`, `pickScreen()`, `copy()`. A colour from any of these is shown live
to whoever asked; nothing is kept until **OK**.

Ready parts, each takes `picker`: `PickerStrip` (`channel`: `hue`, `value`, `alpha`), `PickerFormats` (tabs),
`PickerValue` (field, eyedropper, Copy), `PickerSwatches` (`columns`).

The package is loaded only while a picker is open, into the desktop's process. Translations go to its `i18n/`,
like any package's; it needs no permissions.

## Look switcher packages (`look-switchers`)

The switcher (Meta+Ctrl+T) shows cards of desktop presets and settings profiles. A package draws only the
**contents** of that window: the cards, the tabs, the names. The window, the keyboard (arrows, Tab, Enter, Esc),
closing by a click beside, and what applying a card does belong to the platform. Copy `look-switchers/kvarts`,
change `id`, edit.

`Main.qml` is an `Item` that fills the screen, with `property var model`:

| | |
|---|---|
| `model.tab`, `model.setTab(t)` | `"desktop"` or `"profile"` |
| `model.cards` | `{ id, title, subtitle, picture, widgets, colors, current }`; `picture` is a URL or `""` (then draw from `colors`: `paper`, `ink`, `accent`); `widgets` are rectangles in parts of the screen |
| `model.index`, `model.step(n)` | the card in the middle |
| `model.apply()`, `model.close()` | apply that card; leave without a change |

A package that does not load, or that the desktop crashed or hung with, is replaced by the built-in one. Its own
settings and animation keys go in its `settings.toml` with `extends = "looks"`.

## Other applications

Qt/KDE apps outside Plasma get the colour scheme, icons, fonts and widget style through **qt6ct**
(the session sets `QT_QPA_PLATFORMTHEME=kvarts`, qt6ct plus the Kvarts file dialog; install the `qt6ct` package). `kvarts-look` writes
`~/.config/qt6ct/qt6ct.conf` and the palette `~/.config/qt6ct/colors/Kvarts.conf`, plus `[UiSettings]`
in `kdeglobals` for apps with their own scheme menu. GTK 3/4 and libadwaita apps get the same colours
as `@define-color` lines in a marked block of `~/.config/gtk-{3,4}.0/gtk.css` (the rest of the file is yours).
