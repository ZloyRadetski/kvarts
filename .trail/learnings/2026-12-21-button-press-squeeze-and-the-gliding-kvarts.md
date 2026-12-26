---
title: "Button press squeeze and the gliding selection plate are shared controls, not per-button code"
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 16, tokens: 138671 }
id: l-0c2734f3
scope: repo
status: active
src: agent
touches:
  - packages/file-pickers/kvarts/Main.qml
  - packages/greeter/kvarts/Main.qml
  - packages/launchers/kvarts/Main.qml
  - packages/panels/classic/Main.qml
  - packages/panels/topbar/Main.qml
  - packages/polkit/kvarts/Main.qml
  - packages/session-menu/kvarts/Main.qml
  - packages/widgets/calculator/Main.qml
  - shell/kvarts/modules/ShotEditorWindow.qml
  - shell/kvarts/modules/WidgetDrawer.qml
---

## Decided
Press feel and the moving "chosen" plate live in two shared controls (Press, SlidePlate) so every button gets them with one line. Session menu icons use our own crisp built-in glyphs, because the theme's thin symbolic icons rendered ugly at 36 px.

In the code: shell/qml/Kvarts/Controls/Press.qml, SlidePlate.qml, glyphs.js (system-lock-screen, system-suspend, system-log-out, system-reboot, system-shutdown), Icon.qml `weight`.
Press squeeze and gliding selection exist in two separate implementations: shared QML controls for the shell, and Slint components for the Settings window. A change to "all buttons" is not done until both are touched.

In the code: shell/qml/Kvarts/Controls/Press.qml and SlidePlate.qml (QML); `Plate` and `transform-scale` on each button in crates/kvarts-settings/ui/app.slint (Slint).

## Tried and ruled out
Giving each tile its own opaque background plus a plate under it: the tiles hid the plate. Tiles are now transparent and a separate backdrop row (paper) sits under the plate.
Assuming the QML Press change reached Settings: the user saw no squeeze anywhere in Settings because it is a Slint app.

## Watch out
- A property with a Behavior must not be `readonly` (the session menu failed to load with "fg is a read-only property").
- The plate and backdrop are outside the Row that lays out the tiles, since a Row would move the plate itself; they copy the tile's scale so they shrink with it.
- Only single-line MouseAreas with an id got Press by script; multi-line ones, and big card or row areas, still have no squeeze. Selection in MenuRow lists, TextButton groups and the file picker still switches instantly.
- In Slint a `changed x =>` handler on each item of a `for` loop reports the chosen item's place to a plate that sits outside the layout; the plate must not live in the layout itself.
- A Slint `TouchArea` id is only visible inside its own element, so `transform-scale` using it belongs on that element, not the outer row.
- The launcher plate is one item in the list body that follows whichever row or card is chosen (win.sel); rows report their place from onXChanged/onYChanged.
- install.sh rebuilds Rust crates and can take over 2 minutes.
