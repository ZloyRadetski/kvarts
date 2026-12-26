---
title: "The launcher opens on the screen under the pointer, which only the window manager script can tell"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 3, tokens: 97311 }
id: l-3699cccd
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/shell.qml
---

## Decided
Meta+Space and Alt+F1 open the launcher on the monitor with the pointer. The shortcut is registered in the KWin script, so the script reads the pointer position and sends the screen name with the shortcut; the shell service keeps it in its snapshot and the launcher window is moved there before it is shown. Opened from the taskbar button or the command line it has no preference and uses the first screen.

## Watch out
The D-Bus shortcut call takes the screen name now, so the daemon and the script must be updated together (restart the window service, which reloads the script). The session menu still opens on the first screen.

In the code: cursorOutput() in kwin/scripts/kvarts-wm; `output` in Event::Shortcut and ShellEvent::Snapshot; the Binding on the launcher host in shell/kvarts/shell.qml.
