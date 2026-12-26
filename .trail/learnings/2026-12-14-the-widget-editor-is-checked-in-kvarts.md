---
title: "The widget editor is checked in the hidden session by a temporary timer in a copy of the tree, not by clicking"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 10, tokens: 120660 }
id: l-094ab91b
scope: repo
status: active
src: agent
touches:
  - session/install.sh
---

## Decided
In `shell/kvarts/modules/Widgets.qml` work, copy shell, settings, themes, i18n, kwin and `scripts/kvarts-dev` to a scratch tree (link target), force the editor open there, seed a scratch config and data dir, and let a temporary Timer call the same functions the buttons call, logging the state. Then take a full screenshot.
Why: there is no pointer tool in the repo, and a test copy keeps the user's live desktop and settings untouched.
The user reported dragging with a shifted grab point. Cause: a right press during a left drag opened the desktop menu; the popup took the pointer with neither released nor canceled, the widget stayed "in the hand", and the next drag added the pointer's movement to its stored place instead of where it stood. So the drag areas also accept the right button while held (and ignore it), the desktop menu area is off while dragging, and movement is counted from the rectangle remembered at grab.
Also: selecting a widget must not raise its input area, or a selected widget behind the subject steals the grab from the one seen on top; only its toolbar is raised.

In the code: shell/kvarts/modules/Widgets.qml (grab(), start, acceptedButtons, delegate z).

## Tried and ruled out
Reading the dev script's log as is: the slot lines vanish, because sed and grep buffer and are killed with the session.
An inline QML component nested in another one (`shell/kvarts/modules/WidgetDrawer.qml`) fails to load and takes the whole wallpaper window with it.

## Watch out
A probe property named like an existing function of the widget layer (step) silently breaks undo and fakes a bug.
Running `session/install.sh` makes the old shell process log a "module is not installed" error while files are swapped; check the log after the restart.
In the code: `scripts/kvarts-dev` virtual, KVARTS_DEV_HOOK, KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1, XDG_DATA_HOME with kvarts/builtin linked to packages; use `sed -u` and `grep --line-buffered`; `property bool editing`.
Real drags can be tested in the hidden session: a small Wayland client on org_kde_kwin_fake_input moves and clicks the pointer, with KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 set for the dev script. This works where reading the code did not show the bug.
