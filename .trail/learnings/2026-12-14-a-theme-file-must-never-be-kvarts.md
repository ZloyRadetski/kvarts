---
title: "A theme file must never be named like a package manifest, and Konsole's dialogs are styled by our own Qt style, not replaced"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 8, tokens: 284171 }
id: l-9a6c1786
scope: repo
status: active
src: agent
touches:
  - themes/default.toml
  - kwin/frame/kvarts-frame.cpp
---

## Decided
- "Our window" for a Qt program's confirmation dialog (Konsole's close question) is done by a Kvarts Qt widget style, because the dialog is built inside the program and cannot be swapped for a shell window.
- Only one global theme ships, "Kvarts", charcoal rather than near-black: the user asked for both.
- "My own animation for maximising" meant the preview shown while a window is dragged to the top edge, not the resize effect after it. It is KWin's outline, replaced with our own QML.
- "No frame" windows are rounded by the frame plugin too: the bare theme carries the radius.

## Tried and ruled out
- Naming the theme file after the theme (kvarts.toml): the translation tool took the themes folder for a package and demanded its own catalog.
- Writing a KWin scripted effect for maximising: it animates the resize, not the preview.

## Watch out
- The dialog text was unreadable because the old Kvantum-based "Kvarts" style from the earlier Plasma setup was still selected; our style therefore has a different name.
- Setting QT_PLUGIN_PATH in the running session replaces what the user's environment.d set; keep both paths.

In the code: qt/style (style KvartsUI), themes/default.toml (id "kvarts"), session/kvarts-session (QT_PLUGIN_PATH), ~/.config/environment.d/60-kvarts-plugins.conf.
- A running KWin keeps the old plugin and the outline it already loaded: both change only after logging in again. To see them without that, run a virtual KWin in its own D-Bus session with separate config and data folders, skip screenshot permission checks, and show the preview from a KWin script.

In the code: kwin/outline/outline.qml, kwinrc [Outline] QmlPath (scripts/kvarts-kwinfx), kwin/frame/kvarts-frame.cpp updateBorders, workspace.showOutline, KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1, kwin_wayland --virtual --exit-with-session.
