---
title: Media keys are read below the UI toolkit when recording a shortcut
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-411b19cd
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-keys/src/lib.rs
  - crates/kvarts-keys/src/names.rs
  - crates/kvarts-settings/Cargo.toml
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/src/shortcuts.rs
---

## Decided
Settings reads media and extra keys from the raw window events while recording a shortcut, because the UI toolkit (Slint) has no names for them and drops them silently. F13-F18 of a programmable keyboard arrive as XF86Tools / XF86Launch5-9, so they need the same path.
## Watch out
A new hardware key needs both a name with its Qt code and a mapping from the window event; without the name the daemon cannot parse the stored shortcut. Not yet checked by pressing a real media key.
In the code: watch_extra_keys and extra_key in crates/kvarts-settings/src/shortcuts.rs; SPECIAL and xf86() in crates/kvarts-keys/src/names.rs; slint feature unstable-winit-030.
