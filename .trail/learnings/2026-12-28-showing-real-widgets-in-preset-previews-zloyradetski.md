---
title: "Showing real widgets in preset previews has side effects, so it is not just a matter of creating them"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 4, tokens: 111831 }
id: l-dec9a34e
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/EditorPresets.qml
  - shell/kvarts/modules/LookModel.qml
  - packages/look-switchers/kvarts/Main.qml
  - shell/kvarts/modules/WidgetEditor.qml
  - shell/kvarts/modules/Widgets.qml
  - shell/kvarts/modules/FileWindow.qml
  - packages/clipboard/kvarts/Main.qml
---

## Decided
Nothing is approved or built yet; the user asked for a plan only. Proposed: render each preset's widgets once to an in-memory picture, then destroy them, shared by the widget editor and the look switcher. Waiting for the user's answer.

In the code: both preset previews draw plain rectangles (shell/kvarts/modules/EditorPresets.qml, shell/kvarts/modules/LookModel.qml with packages/look-switchers/kvarts/Main.qml). The "Add" list in shell/kvarts/modules/WidgetEditor.qml already creates widgets live with no store and no settings.

## Watch out
- A created widget does real work: some start system load or sound spectrum watching or touch Bluetooth, and some notify or write their data.
- Leaving out the store does not hide personal content: widgets fed by shared services (notification history, for one) still show it.
- Widget settings are turned into theme and wallpaper colours inside the desktop layer itself (shell/kvarts/modules/Widgets.qml), so a preview needs that moved to a shared place.
- Edge and corner resize grips are already written twice (shell/kvarts/modules/FileWindow.qml, packages/clipboard/kvarts/Main.qml); resizing widgets from all sides should not add a third copy.
- Not checked: whether a picture can be grabbed from a widget that is not shown.
