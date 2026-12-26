---
title: "Apps with their own notification sound: we claim sound support, and others get a per-app switch"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 7, tokens: 56669 }
id: l-a598d047
scope: repo
status: active
replaces: l-d61030ed
src: agent
touches:
  - crates/kvarts-notifyd/src/main.rs
  - settings/69-sounds.toml
---

## Decided
The server advertises sound support, so apps that ask (Telegram Desktop) send their own sound or ask for silence instead of adding ours to theirs. A file the app sends plays even with system notification sounds off, because it is the app's own sound and is muted in the app. Apps that play a sound and say nothing get a switch each in the sound settings, listing every app that has notified. The user accepted this plan, for all apps and not only Telegram.
In the code: sound_of in crates/kvarts-notifyd/src/main.rs; crates/kvarts-config/src/notify_apps.rs; look.sound_muted_apps (kind = "apps") in settings/69-sounds.toml.

## Tried and ruled out
Detecting from PipeWire streams whether an app plays its own sound: our sound would have to be delayed and it can guess wrong.

## Watch out
No app is muted by default: none was checked well enough to ship in that list. Telegram probably hides its notification volume slider now (read from upstream source, not seen).
