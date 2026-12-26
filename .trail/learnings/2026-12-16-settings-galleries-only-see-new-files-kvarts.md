---
title: Settings galleries only see new files when the page is rebuilt; live refresh is planned but not built
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 77170 }
id: l-7bc49a58
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-configd/src/main.rs
---

## Decided
Nothing built yet: the user asked for a plan only. Proposed: react to kernel file events for the open page's gallery folders, make thumbnails off the interface thread, and refresh only the gallery row. The user wants no performance cost.

## Tried and ruled out
Rescanning folders on a timer is not proposed, because it costs work while nothing changes.

## Watch out
Thumbnails are made while the page is being built and the interface waits for them, so refreshing after a bulk copy would freeze the window. Themes are cached and need reloading. A package that brings its own settings section still needs a restart of Settings.

In the code: crates/kvarts-settings/src/main.rs (make_row, rebuild, the 500 ms timer in main), crates/kvarts-config/src/packages.rs (cards, wallpaper_cards), an existing inotify watcher in crates/kvarts-configd/src/main.rs (spawn_inotify).
