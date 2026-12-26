---
title: Telegram sounds twice because our notification server does not say it handles sound
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 41765 }
id: l-d61030ed
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-notifyd/src/main.rs
---

## Decided
Nothing implemented or approved yet; this is the cause and the proposed fix. Telegram Desktop only asks the server to play its sound, or to stay silent, when the server advertises sound support. We do not, so it plays its own sound and we add the system one on top. Proposed: advertise it and play the file the app sends.
In the code: get_capabilities and notify in crates/kvarts-notifyd/src/main.rs; hints sound-file and suppress-sound; upstream tdesktop platform/linux/notifications_manager_linux.cpp.

## Tried and ruled out
Guessing from PipeWire streams whether an app plays its own sound was not proposed: it means delaying our sound and guessing.

## Watch out
Advertising sound support without playing sound-file leaves Telegram silent. Telegram probably hides its notification volume slider then. Read from upstream source only, not checked live on the AyuGram fork.
In the code: `kvarts-look play` takes an event name, not a file path.
