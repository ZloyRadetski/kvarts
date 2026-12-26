---
title: "Slint windows cannot loop by calling a function from itself, so list type-ahead lets each row answer"
author: Kvarts
date: 2026-12-26
branch: worktree-agent-ad80b24ddeae44151
cost: { minutes: 75, tokens: 528404 }
id: l-08b0f932
scope: repo
status: active
src: agent
touches:
  - settings/20-appearance.toml
  - crates/kvarts-settings/src/displays.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/src/net.rs
  - crates/kvarts-settings/ui/app.slint
  - settings/63-displays.toml
  - crates/kvarts-ui/ui/kit.slint
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-wmd/src/main.rs
  - crates/kvarts-wmd/src/outputs.rs
---

## Decided
A dropdown's type-ahead bumps a counter; every row checks its own name when it changes and the nearest match after the current row wins.

## Tried and ruled out
A function that calls itself: the Slint compiler rejects it as a binding loop.

## Watch out
A component's own root cannot read `parent`; leave its geometry unset and it fills the parent. The kit is compiled by its users' build scripts, so its tests pass while the kit is broken: build kvarts-settings after editing it.

In the code: Dropdown, HintFor and Hints in crates/kvarts-ui/ui/kit.slint.
