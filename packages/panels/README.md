# Panel packages

A panel is any QML you like: `Main.qml` whose root is usually a Quickshell `PanelWindow`. The shell
creates one per screen and passes `screen`. Nothing about the built-in dock is required.

```qml
import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0           // Windows, Apps, Config, Theme, Anim, Shell, Notifications
import Kvarts.Controls 1.0  // AppIcon, TaskMenu, TaskTip, TrayItem, KbLayout, Player, SystemStatus, Fx, MenuList
                           // hints and right-click menus: BarTip, ContextMenu; a clock with a calendar: ClockArea { bar: win }
                           // applets: AppletHost { name: "volume" }; their menus: PanelPopup, AppletButton, LevelSlider, ListRow

PanelWindow {
    anchors { bottom: true; left: true; right: true }
    implicitHeight: 40
    color: Theme.sheet
    Row { Repeater { model: Windows.taskbar; delegate: AppIcon { required property var modelData; app: modelData.app; size: 24 } } }
}
```

What the Kvarts API gives you:

* `Windows.windows` / `Windows.taskbar` — `{id, title, app, minimized, attention, output, x, y, w, h}`; `Windows.active`;
  `Windows.groups` / `Windows.groupKeys` (windows per app + pinned apps); `activate(id) close(id) minimize(id)
  toggleGroup(g) launch(app)`.
* `Windows.requestThumbnails(ids)`, then `Windows.thumbnails[id]` — pictures of windows (file URLs).
  `TaskTip { bar: win }` is the ready-made hover card: `hover(item, key)` / `leave(key)`.
* `DragHover { anchors.fill: parent; delay: 500; onTriggered: … }` — something dragged and held here fires once.
  It takes no drop unless your `onDropped` accepts it. `Windows.raiseGroup(g)` brings a group forward and never minimizes.
* `Windows.isLaunching(app)` — started, and its window is not there yet; such an app is already in `Windows.groups`.
  `LaunchPulse { running: … }` turns it into the `zoom` / `fade` / `lift` the user chose for the icon.
* `Apps.pinned`, `Apps.pin(app)`, `Apps.unpin(app)`, `Apps.launch(app)`.
* `Shell.isOpen("launcher")`, `Shell.toggle("launcher")` — the launcher's open state.
* `Notifications.list`, `dismiss(id)`, `invoke(id, action)`.
* `Config.get(key, fallback)` — any setting.
* `I18n.tr("English text")`, `I18n.trc(context, text)`, `I18n.trn(one, other, n)` — translated text
  (catalogs in your package's `i18n/`, see `docs/LOCALIZATION.md`).
* `Theme.*` — colours (`well sheet paper button raised line plate ink inkBright dim faint accent red gold`),
  `fontUi fontMono radius border`.
* `BarShape { bar: win; item: background }` — for a panel whose window or clickable area is larger than the visible bar:
  tells the window manager's effects (snow) where the bar really is. If the bar glides, add `rest: Qt.rect(…)` (where it is going,
  without the animation) and `ms: Anim.ms(220)` (its duration, `Easing.OutCubic`), and the snow glides with it.
* `Anim.ms(220)` — a duration scaled by the user's animation speed (0 = animations off);
  `Fx { target: item; shown: open; event: "menu" }` plays the user's chosen effect.
* `Shell.isOpen("launcher")`, `Shell.toggle("launcher")`.

* `BarEditor { … }` — editing the panel in place: parts are dragged along the bar, pulled off it, brought from a card;
  programs of the window list and tray icons are hidden there. What the panel has to do for it is at the top of
  `shell/qml/Kvarts/Controls/BarEditor.qml`; `kvarts/` is the example. `Shell.editPanel(win.screen)` opens it.
* `Windows.groups` leaves out the programs hidden from the taskbar; `Windows.allGroups` has them too.

`TaskMenu` and `TrayItem` expect the window to have `pos` ("bottom" | "top" | "left" | "right") and
`menuOpen` (bool) properties. See `classic/` and `topbar/` for two small complete panels.

## Permissions

Declare what the package uses in `kvarts.toml`, e.g. `permissions = ["windows.read", "windows.control", "media", "audio", "power"]` (the names are in
docs/ARCHITECTURE.md §6). Settings shows the list at install, and the services refuse the rest: without
the permission the call does nothing and the data does not arrive.
