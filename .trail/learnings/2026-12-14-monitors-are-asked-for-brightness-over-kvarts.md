---
title: "Monitors are asked for brightness over DDC only when the set of screens changes, because DDC freezes drawing"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 21, tokens: 285153 }
id: l-b23dcbaa
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-settings/src/about.rs
  - crates/kvarts-settings/src/displays.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-wmd/src/brightness.rs
  - crates/kvarts-wmd/src/outputs.rs
  - docs/APPLETS.md
  - i18n/ru.po
---

## Decided
Opening the brightness menu shows the last known values; monitors are asked again only when screens are plugged, unplugged or switch HDR, or after a failed write. On the user's NVIDIA machine with two monitors, asking on every opening delayed the menu's first frame from about 40 ms to 550-800 ms.
The price: a change made with the monitor's own buttons is not seen until one of those events or a service restart.
The config daemon runs a setting's apply command right in its socket command handler. Night light switched from the panel menu did nothing: the handler updated the in-memory store and saved it, so the watcher compared the file with an already updated copy and saw no change. Settings changed by editing the file did apply, which hid the bug.
The search daemon runs with a cap on glibc heaps: it reached 244 MB on the live session, against 33 MB instead of 52 MB after three reindexes in a side-by-side run.

## Tried and ruled out
Blaming the popup animation or QML: the same popup without a DDC query draws in 36-46 ms.
Switching off the wallpaper's always-on circle-mask layer: no change in memory or video memory (216 vs 219 MB).
The same heap cap for the window service: its 83 MB after ten minutes could not be reproduced (5-7 MB after 800 reads with or without it).
A shell-wide Qt render loop or software renderer setting: saves 16 or 44 MB per process in an empty Quickshell, but programs started from the panel inherit the variables, and software rendering drops shader effects.

## Watch out
Writing brightness is DDC too, so dragging the slider can still stutter; not measured.
In the code: crates/kvarts-wmd/src/brightness.rs (Ddc cache, ask_monitors).
The hidden dev session only logs apply commands, so check the effect on the real session (KWin's NightLight D-Bus properties).
In the code: crates/kvarts-configd/src/main.rs (on_cmd, apply_changes).
The large remaining saving is putting the idle slots into one process, which gives up their crash isolation; that is the user's choice.
In the code: session/systemd/kvarts-searchd.service; shell/kvarts/shell.qml accepts a comma list in KVARTS_SLOT.
