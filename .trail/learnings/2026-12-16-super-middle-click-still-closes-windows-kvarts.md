---
title: "Super + middle click still closes windows by default, so it also hits the taskbar and wallpaper"
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-629bf56b
scope: repo
status: active
replaces: l-392f9eaa
src: agent
touches:
  - settings/61-mouse.toml
---

## Decided
Nothing final. The default for Modifier + middle button was set to "none" and, five minutes later, put back to KWin's native "close". The reason for putting it back was not recorded. The bug (panel and wallpaper can be closed, then are rebuilt with a flash) is therefore still present.

## Tried and ruled out
Shortening the rebuild only shortens the flash. A KWin rule closeable=false did not touch existing layer windows. A private-API KWin plugin was declined at the time because it needs a rebuild with every KWin update and could crash the session.

## Watch out
Do not trust the older note saying the default is "none".
In the code: settings/61-mouse.toml (wm.binds), commits af5d3f7 and 4310e7e.
