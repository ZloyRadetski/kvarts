---
title: "Taskbar icons for apps installed after the shell started come from a disk lookup, not Qt's cache"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 14, tokens: 30620 }
id: l-cd5ea974
scope: repo
status: active
src: agent
touches:
  - packages/launchers/kvarts/Main.qml
  - packages/launchers/kvarts/i18n/ru.po
  - packages/launchers/kvarts/i18n/template.pot
  - crates/kvarts-ctl/src/icons.rs
  - crates/kvarts-ctl/src/main.rs
  - shell/qml/Kvarts/Controls/AppIcon.qml
  - shell/qml/Kvarts/Icons.qml
  - shell/qml/Kvarts/qmldir
---

## Decided
Icons Qt cannot find are looked up by `kvarts-ctl icon NAME…`, which reads the disk afresh (current icon theme, what it inherits, hicolor, pixmaps). The shell asks through a small Icons service in batches and asks again after the list of applications changes. The fix is general, not per app.
The launcher pins an app with Ctrl+P, a right click or the PIN label on its row; the pin goes to the same file the taskbar menu uses.

## Tried and ruled out
Blaming the icon file or the window class for Ghostty: the file was in hicolor and the class matched. A fresh shell found it at once.

## Watch out
Qt's icon lookup is built once at start: a test shell never saw an icon created 10 s after it started. Do not trust Quickshell.iconPath for anything installed while the shell runs.
In the code: crates/kvarts-ctl/src/icons.rs, shell/qml/Kvarts/Icons.qml, shell/qml/Kvarts/Controls/AppIcon.qml.
