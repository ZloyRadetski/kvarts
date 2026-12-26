---
title: "Super + middle click does nothing by default, because KWin's close cannot be kept off the taskbar and desktop"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 6138 }
id: l-392f9eaa
scope: repo
status: active
replaces: l-8ade735a
src: agent
touches:
  - settings/61-mouse.toml
  - slots.toml
---

## Decided
The default for Modifier + middle button is "none". KWin's close binding hits every layer window and the shell cannot veto it; the rebuild after close flashes the panel and wallpaper. The user chose to drop the default action rather than build a KWin plugin on private API (it would need a rebuild with every KWin update and could crash the session). The slot flag closable (slots.toml) stays: if the user binds Close again, notifications are dismissed instead of coming back.

## Tried and ruled out
Shortening the rebuild only shortens the flash. A KWin rule closeable=false did not touch existing layer windows.

## Watch out
Re-binding the middle button to Close in Settings brings the panel/wallpaper flash back. The user's saved binds are in ~/.local/share/kvarts/settings.d; applying a changed default needs kvarts-wmmouse run once.
In the code: settings/61-mouse.toml (wm.binds), scripts/kvarts-wmmouse.
