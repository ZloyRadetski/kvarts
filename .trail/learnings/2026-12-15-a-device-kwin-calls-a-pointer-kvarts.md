---
title: "A device KWin calls a pointer is not necessarily a mouse, so a mouse picker has to filter and group them"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 12, tokens: 151565 }
id: l-0eeb6ba0
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/mice.rs
  - settings/61-mouse.toml
  - crates/kvarts-settings/src/main.rs
  - i18n/ru.po
  - i18n/template.pot
  - crates/kvarts-config/src/lib.rs
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-config/tests/data.rs
---

## Decided
Nothing built yet. A per-mouse picker was requested; it cannot simply list every device KWin reports as a pointer.
The Mouse page has a device picker; its rows read from and write to KWin directly and take effect at once, with no Save. KWin already stores them per device, so a second copy in Kvarts' config could only disagree or overwrite what a new mouse or KDE set. Global themes therefore cannot set mouse settings.
Changes on the Mouse page are unsaved edits until Save, like the rest of Settings, although the values still live in KWin per device and Kvarts keeps no copy. This replaces the earlier "take effect at once, with no Save" in this file.

## Watch out
- Headsets, a receiver's "Consumer Control" entry and the ydotool virtual device report themselves as pointers.
- One physical mouse can show up as two pointer entries, with different acceleration profiles on each.
- The current settings script sets values once, on the devices present at that moment. Whether anything reapplies them to a newly plugged mouse was not checked.

In the code: scripts/kvarts-input loops over /org/kde/KWin/InputDevice/event* filtering only on `pointer`. Properties seen on the junk entries: keyboard=true, supportedButtons=0 (ydotoold: 255). deviceGroupId is a candidate for grouping (not verified).
A physical mouse is several KWin nodes; they share deviceGroupId and are written together.

In the code: a manifest field with `live = "<property>"` (crates/kvarts-config/src/mice.rs, settings/61-mouse.toml).
An unsaved mouse edit is keyed by device, so picking another mouse must not carry it over.

In the code: crates/kvarts-settings/src/main.rs, live_stage and live_save.

## Tried and ruled out
One value applied to every pointer by a script: it hit headsets and ydotool too and could not differ between mice.
Writing to KWin on every change: Save stayed grey and the user reported it as broken.
