---
title: "Preset previews are one-off snapshots of the real widgets, which must draw invented content and touch nothing while being pictured"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 26, tokens: 425360 }
id: l-9f83ab42
scope: repo
status: active
replaces: l-dec9a34e
src: agent
touches:
  - shell/kvarts/modules/WidgetColors.qml
  - shell/kvarts/modules/WidgetSettings.qml
  - shell/kvarts/modules/Widgets.qml
  - tests/widgets/ink.qml
  - docs/WIDGETS.md
  - docs/facet/components.md
  - kwin/mouse/kvarts-mouse.cpp
  - packages/clipboard/kvarts/Main.qml
  - shell/kvarts/modules/FileWindow.qml
  - shell/kvarts/modules/widgetGrid.js
---

## Decided
Built and installed: each preset's widgets are drawn off screen once, at their real places and with their real settings, grabbed into a picture kept in memory, then destroyed. The user chose snapshots in the active state (a sound widget looks as if music plays) and placeholders for anything personal. Used by the widget editor's preset page; the look switcher still draws rectangles.

A widget knows it is being pictured from its parent and must then invent its content, subscribe to nothing and hold still. A widget with a store gets only its own sample, in memory.

In the code: shell/kvarts/modules/DesktopSnapshot.qml; widgets declare `preview` and `sample` (docs/WIDGETS.md, "Виджет в превью"); colours, settings and shadow come from WidgetColors, WidgetSettings and WidgetShadow, shared with the desktop.

## Tried and ruled out
- Live widgets on the cards: they would load the system, read personal data and keep running.
- Passing `preview` as an initial property of the loader: a widget without that property logs an error, so it is read from the parent instead.

## Watch out
- A new widget that does nothing about `preview` is pictured as it is, with whatever real data it reads.
- A widget left black in the preview may simply be that colour on the desktop too: a picture whose accent is nearly black makes the sound bars invisible.
- To check, open the editor's preset page in the hidden session; presets.json written inside it is forgotten.
