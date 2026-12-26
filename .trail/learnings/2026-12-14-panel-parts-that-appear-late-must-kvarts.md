---
title: "Panel parts that appear late must size themselves from data, not from being visible"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 3, tokens: 64129 }
id: l-3f9929a6
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/Volume.qml
  - packages/panels/kvarts/Main.qml
  - docs/ARCHITECTURE.md
---

## Decided
- A panel part's width and height come from its own data (is there a sound device, a battery, a player). The panel hides a part with zero size, and a child of a hidden item reads "not visible", so a part that sizes itself from visibility stays hidden for good when its data arrives after startup. Sound and battery always arrive late.
- Symbolic icons are painted in the theme's text colour: as they come they are dark on a dark panel.

## Watch out
- A positioner counts only visible children, so it has the same trap, and its implicit size cannot be assigned: wrap in a plain item.
- The test VM had a package installation cut off earlier: several packages are half present (empty files, nothing in the package database). The missing sound bridge package was one of them. Missing things in the VM are not automatically Kvarts bugs.

In the code: shell/qml/Kvarts/Controls/Volume.qml (shown), Player.qml, SystemStatus.qml; packages/panels/kvarts/Main.qml (empty). In the VM: pipewire-audio, pipewire-pulse.
