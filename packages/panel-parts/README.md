# Panel parts

A panel part is one piece of a panel (clock, weather, a note …) that lives in the **panel's layout**.
It is a package of its own: a folder in `~/.local/share/kvarts/panel-parts/<id>/` with

```
my-part/
  kvarts.toml      id, version, api = 1, slot = "panel-part", name, description
  Main.qml         the part: an Item with implicit size; `import QtQuick` + `import Kvarts 1.0` only
  settings.toml    optional: options of the part, shown on the Taskbar page while the part is in the layout
```

Put the id in the layout of the Kvarts dock (Settings → Taskbar → Layout, `panels.kvarts.layout`):
`menu,|,tasks,spacer,note,clock`. configd publishes every installed part that runs as `parts.<id>`.

The panel sets `bar` on the part: `bar.slot` is the thickness available, `bar.vertical` says whether the
bar stands at a screen side, `bar.iconSize` … The glass of a panel may turn light over a bright picture, so what lies
right on the panel takes its colour through `Glass.ink(bar, Theme.ink)`; `AppletButton` and `PanelPopup` see to it themselves. A part reads its options with `Config.get("panel-parts.<id>.<key>", fallback)`;
`settings.toml` declares them (the same format as `settings/*.toml`, `extends = "applets"`, every key starting
with `panel-parts.<id>.`). A part needs the same rules as any package: no `Process`, no sockets — what is
missing goes into the `Kvarts` API. `note/` is the smallest example; `awake/` keeps the computer awake (add `awake` yourself); `privacy/` stands on the panel only while the screen, the microphone or the camera is in use; `proxy/` shows the system proxy (`Network.proxy`) and is not in the default layout: add `proxy` to it yourself.
`quick/` puts sound, power and connections behind one button of the panel: tiles (`SwitchTile`), levels, and pages inside the
same menu (`PanelPopup.inner`, `back()`). It is not in the default layout either.

A part that is a package from a newer or older API, or whose manifest is broken, is not loaded; the panel leaves its
place empty and `slots.panel-part.<id>.reason` says why.

Deprecated: a name in the layout that is no built-in part and no panel-part package is still loaded from
`~/.config/kvarts/parts/<name>.qml`. Move such a file into a package; the old folder will go.

## Applets: a part with a menu

`volume/` is the example. `Main.qml` draws an `AppletButton` (`import Kvarts.Controls 1.0`) and a `PanelPopup`
whose `content` is the menu (`Popup.qml`). The menu opens at the
panel's edge, one at a time, closes on Esc or a click elsewhere and plays `anim.popup`.

Build the menu from the shared pieces so that every applet looks and moves alike:

- `MenuColumn`: the body. Its rows come in one after another when the menu opens, and a row shown later fades in.
- `SectionLabel`: a caps heading with a hairline. It takes an optional `note`, and an `action` word at the right.
- `LevelRow`: an icon plate (mute on click), a name with its value, and a slider. `app` shows a program's own icon.
- `SwitchRow`: a whole-row toggle.
- `MenuRow`: a pick from a list.
- `ExpandRow`: a row that unfolds its details: a network, a device.
- `Segmented`: one of a few, side by side.
- `MenuNote`: the empty state.
- `CoverArt`, `MediaButtons`, `MediaProgress`: the player's pieces.

The header's `actions` hold the master switch and the gear. `PanelPopup` keeps its size while open, so `Main.qml`
gives `menuHeight` from what will be shown. A panel of your own puts an
applet on itself with `AppletHost { name: "volume" }`. An installed package of the same name replaces the shipped
one; if it does not load, the shipped one is shown.

## Permissions

Declare what the package uses in `kvarts.toml`, e.g. `permissions = ["network"]` (the names are in
docs/ARCHITECTURE.md §6). Settings shows the list at install, and the services refuse the rest: without
the permission the call does nothing and the data does not arrive.
