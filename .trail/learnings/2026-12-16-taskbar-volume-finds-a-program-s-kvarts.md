---
title: "Taskbar volume finds a program's sound by the window class in its desktop file, not by the window's app name"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 2, tokens: 21710 }
id: l-7efc36e3
scope: repo
status: active
replaces: l-d0b7a292
src: agent
touches:
  - packages/panels/kvarts/Main.qml
---

## Decided
Wheel volume on a taskbar icon also searches by the desktop file's StartupWMClass. spotify-launcher's name and command never match the sound stream, which calls itself "Spotify".

## Tried and ruled out
Adding each window's app name to the search did nothing: the window bridge already maps the window to the desktop file id (spotify-launcher), so it is the same name again. It was committed without checking the live value and the user still saw "No sound".

## Watch out
The Spotify sound stream has no process id or binary on the stream itself, only the application name. Check the match against the running program before calling it fixed.
In the code: `applyVolume` in `packages/panels/kvarts/Main.qml`; a scratch Quickshell shell with `QML_IMPORT_PATH=~/.local/share/kvarts/qml` can call `Audio.changeAppVolume(..., 0)` (-1 means not found); `wm.sock` snapshot shows window app names.
