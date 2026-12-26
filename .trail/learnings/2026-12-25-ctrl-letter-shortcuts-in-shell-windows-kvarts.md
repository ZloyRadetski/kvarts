---
title: "Ctrl letter shortcuts in shell windows work on the Russian layout, so no scan-code handling was added"
author: Kvarts
date: 2026-12-25
branch: worktree-agent-ad15ca5400b86d579
cost: { minutes: 31, tokens: 193553 }
id: l-42c2148d
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-shelld/src/screen_pick.rs
  - crates/kvarts-wmd/src/cast.rs
  - crates/kvarts-wmd/src/portal.rs
  - shell/kvarts/modules/ScreenPickOverlay.qml
  - scripts/kvarts-shot
  - settings/77-recording.toml
  - shell/kvarts/modules/ShotEditorWindow.qml
  - packages/recorder/kvarts/Main.qml
  - packages/recorder/kvarts/i18n/ru.po
---

## Decided
The screenshot editor keeps comparing Qt key values for Ctrl+Z/C/S/T/G, because Qt on Wayland already gives the Latin letter for Ctrl+Cyrillic when the keymap also has a Latin layout.

## Tried and ruled out
Matching by native scan code: not needed, because a small program using xkbcommon (us,ru keymap, ru group active) and Qt's keysym-to-key call with modifiers returned the Latin key for all five letters. Not confirmed by pressing keys in the live session.

## Watch out
With only a Russian layout configured the shortcuts would fail, because there is no Latin letter to fall back to.
In the code: shell/kvarts/modules/ShotEditorWindow.qml, key handling.
