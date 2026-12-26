---
title: "Screenshots and screen recording get our own tool, not Spectacle"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 32, tokens: 190414 }
id: l-79feb842
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/manifest.rs
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-proto/tests/wire.rs
  - crates/kvarts-sessiond/src/awake.rs
  - crates/kvarts-sessiond/src/main.rs
  - docs/ARCHITECTURE.md
  - docs/PLAN.md
  - packages/panel-parts/README.md
  - packages/panel-parts/awake/Main.qml
  - packages/panel-parts/awake/i18n/ru.po
---

## Decided
The user chose an own tool on 2026-12-17, although Spectacle with hotkeys was recommended as much cheaper.
Before clicking by coordinates from a VM screen dump, move the pointer somewhere first and find where the cursor shows in the dump; correct x by that offset.

## Tried and ruled out
Making Spectacle a dependency and only binding keys to it: rejected by the user.
Clicking the coordinates seen in the dump: the click landed far from the icon, because the 1818x1030 dump wraps horizontally (taskbar clock showed at the left edge).

## Watch out
The shared API (area selection, capture) is agreed with the user before any code.
In the code: docs/PLAN.md stage 2.
In the code: QMP screendump of vm/run-vm.sh (virtio-vga); the offset seen was 1150 px.
