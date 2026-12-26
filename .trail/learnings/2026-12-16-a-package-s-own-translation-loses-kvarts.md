---
title: "A package's own translation loses to the shared catalog for the same English string"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 44003 }
id: l-907fac43
scope: repo
status: active
src: agent
touches:
  - packages/session-menu/kvarts/Main.qml
  - crates/kvarts-config/src/i18n.rs
---

## Decided
The session menu's button labels carry their own translation context and short Russian nouns, so they fit the tiles.

## Tried and ruled out
Editing only the package's Russian file does nothing for a string the shared catalog also has: all catalogs are merged into one and the shared one wins. That is why the menu showed the longer search-result wording and cut it off.

## Watch out
Any package label that repeats a shared English string needs a context to get its own wording.
In the code: `I18n.trc("session menu", …)` in packages/session-menu/kvarts/Main.qml; priority order in `dirs()` of crates/kvarts-config/src/i18n.rs.
