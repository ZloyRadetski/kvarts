---
title: "Widget settings were lost on restart because a widget's file was read only if the widget asked for a store"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 2, tokens: 35721 }
id: l-3db58e8c
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/WidgetStore.qml
  - shell/kvarts/modules/Widgets.qml
  - crates/kvarts-taskmgr/src/main.rs
  - crates/kvarts-taskmgr/src/procs.rs
  - packages/widgets/soundbar/Main.qml
  - shell/qml/Kvarts/Spectrum.qml
---

## Decided
The per-widget data file is read when the store is created, for every widget. Settings live in that file, so a widget that keeps nothing itself (clock, player) must still have it loaded.
In the code: shell/kvarts/modules/WidgetStore.qml `Component.onCompleted: read()`; Widgets.qml used to call `kept.read()` only in `onLoaded` when the widget had a `store` property.
Every desktop widget gets a blurred shadow by drawing it into a texture and blurring that. A widget that changes often (the sound bar, ~30 redraws a second) must not have it: the blur is redone each time. A widget opts out with `readonly property bool noShadow: true`. Spectrum frames are limited to about 30 a second in the shared Spectrum singleton.
In the code: shell/kvarts/modules/Widgets.qml `layer.enabled: desk.shadow && !w.held && !(body.item && body.item.noShadow)`; packages/widgets/soundbar/Main.qml; shell/qml/Kvarts/Spectrum.qml (skips a line if under 30 ms since the last).

## Tried and ruled out
Nothing tried on the drag lag beyond two guesses (see below); not measured.
Nothing measured: no one could drag a widget with a mouse in the session, so the lag cause is a reasoned guess, not a profile.

## Watch out
- Before the fix the first changed option rewrote the whole file with only that change, so older values were gone for good.
- Drag lag is not confirmed fixed: the shadow layer is off for the held widget and guide arrays are reassigned only when they differ. Not tested with a real mouse. Other suspects: parallax Translate, shadow layers of the other widgets, widgets that keep redrawing (player, spectrum).
In the code: Widgets.qml `layer.enabled: desk.shadow && !w.held`, `aim()`.
The user reported lag while moving a widget twice; after these changes it was not confirmed gone. Next suspects: parallax Translate, shadows of other widgets, the Canvas in the sound bar (CPU 2D drawing, could become bars/Shapes in the scene graph).
