---
title: "Taskbar volume must match sound streams by the window's own name too, not only by the pinned launcher"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 41757 }
id: l-d0b7a292
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
  - shell/qml/Kvarts/Audio.qml
---

## Decided
Wheel volume on a taskbar icon also searches by what the program's windows call themselves. A pinned app is grouped under its desktop file (spotify-launcher), while its window and sound stream call themselves "spotify", so it showed "No sound".

## Watch out
Some sound streams carry neither process id nor binary name on the stream itself (Spotify has only the application name there; the id is on the PipeWire client), so matching by process id alone misses them.
In the code: `applyVolume` in `packages/panels/kvarts/Main.qml`, `Audio.changeAppVolume` in `shell/qml/Kvarts/Audio.qml`; check with `pactl list sink-inputs`.
