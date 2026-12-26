---
title: "The taskbar is edited on the bar itself through one shared editor, and its window grows once instead of opening a second one"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 40, tokens: 450089 }
id: l-7ae5096f
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/manifest.rs
  - crates/kvarts-config/src/slots.rs
  - crates/kvarts-config/src/store.rs
  - docs/ARCHITECTURE.md
  - docs/lithic/components.md
  - i18n/ru.po
  - i18n/template.pot
  - packages/panel-parts/awake/kvarts.toml
  - packages/panel-parts/bluetooth/kvarts.toml
  - packages/panel-parts/brightness/kvarts.toml
---

## Decided
The user found arranging the panel through a list in Settings inconvenient. The parts are now dragged on the bar itself, with a card beside it for adding parts and for hiding programs and tray icons. The editor is a shared control, so another panel can use it. The panel's own window grows to a fixed size while editing, because one drag has to go from the card to the bar and off it again, and two windows cannot share a drag.
Programs hidden from the taskbar still appear while they ask for attention; a tray icon set to "never" does not.

## Tried and ruled out
Drag tests that start a new fake-pointer client for every step: when the client exits with the button held, the release never arrives and the drag looks stuck. One client kept open and fed through a pipe works.

## Watch out
The order changes only after the dropped part has slid into its place, otherwise the row jumps. The settings echo back an older order for a moment after a change, so it is ignored for 600 ms.
A field in a per-monitor settings section becomes per-monitor itself; buttons are not allowed there.
In the code: shell/qml/Kvarts/Controls/BarEditor.qml, packages/panels/kvarts/Main.qml, settings/30-dock.toml.
