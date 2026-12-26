---
title: "Plain wheel on a taskbar icon changes app volume, and HDR screens take brightness from the window manager, not DDC"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 6, tokens: 140131 }
id: l-74fb3135
scope: repo
status: active
replaces: l-5468a597
src: agent
touches:
  - packages/panels/kvarts/Main.qml
  - settings/61-mouse.toml
  - crates/kvarts-wmd/src/brightness.rs
  - crates/kvarts-wmd/src/outputs.rs
  - crates/kvarts-settings/ui/app.slint
---

## Decided
The plain wheel over a taskbar icon changes that program's volume; Super + wheel stays with the window manager and maximizes (the user asked for exactly this split).
A monitor with HDR on gets its brightness through KWin (kscreen), because it silently ignores DDC/CI writes then. Every other external monitor goes through DDC, and the worker reads the value back so a refusal shows on the slider.
Picture settings on the Displays page appear only for what kscreen reports for that screen.
To check how a Settings page looks, run the hidden session with KWin's screenshot permission check switched off.

## Tried and ruled out
Holding Super for the volume did not work while the window manager bound Super + wheel: it consumes the wheel over panels too. Unbinding it lost maximize, so the modifier was dropped.
Making only the hidden screen taller does not show a whole Settings page: the window keeps its preferred height, so raise both and restore them before committing.

## Watch out
kscreen JSON keeps the HDR key when HDR is off but drops the brightness key. The hidden session has no HDR outputs: to see those rows, put a fake `kscreen-doctor` that prints saved real JSON first in PATH.
Brightness and HDR in the hidden session or in tests act on the real monitors: note the values and restore them. The hidden session only logs apply commands.
In the code: `packages/panels/kvarts/Main.qml`, `settings/61-mouse.toml`, `crates/kvarts-wmd/src/brightness.rs`, `crates/kvarts-wmd/src/outputs.rs`, `crates/kvarts-settings/ui/app.slint` (preferred-height), `KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KVARTS_DEV_HOOK=hook.sh scripts/kvarts-dev virtual`.
