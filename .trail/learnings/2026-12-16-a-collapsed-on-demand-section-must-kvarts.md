---
title: "A collapsed on-demand section must be hidden too, or it keeps its old height"
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-77c3b331
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/MenuList.qml
---

## Decided
Anything loaded on demand inside a vertical list is hidden while it is not loaded. Unloading alone leaves its last height behind, so menus and cards do not shrink back.

## Tried and ruled out
A quick headless check with a plain item and no window did not reproduce it and made the cause look wrong. It showed up only in a real window with the same nesting as the tray menu: a list loading another list from a file.

## Watch out
Any new expandable row built the same way has the same trap. Check collapse, not only expand.

In the code: `visible: active` on the submenu `Loader` in `shell/qml/Kvarts/Controls/MenuList.qml`. Test with `QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 /usr/lib/qt6/bin/qml` and a `Window`.
