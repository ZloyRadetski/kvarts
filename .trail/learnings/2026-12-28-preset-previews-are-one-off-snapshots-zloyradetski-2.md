---
title: "Preset previews are one-off snapshots of the real widgets, taken only while the cards are on screen and drawing invented content"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 20, tokens: 273333 }
id: l-8ca97ff8
scope: repo
status: active
replaces: l-9f83ab42
src: agent
touches:
  - docs/WIDGETS.md
  - i18n/ru.po
  - i18n/template.pot
  - packages/widgets/breath/Main.qml
  - packages/widgets/calculator/Main.qml
  - packages/widgets/controls/Main.qml
  - packages/widgets/counter/Main.qml
  - packages/widgets/devices/Main.qml
  - packages/widgets/devices/i18n/ru.po
  - packages/widgets/devices/i18n/template.pot
---

## Decided
Both preset previews, in the widget editor and in the look switcher, show the preset's real widgets: drawn off screen once at their real places and settings, grabbed into a picture kept in memory, then destroyed. The user chose snapshots in the active state (a sound widget looks as if music plays) and placeholders for anything personal. The switcher keeps its pictures between openings, so only the first opening shows bare rectangles for a moment.

A widget knows it is being pictured from its parent and must then invent its content, subscribe to nothing and hold still. A widget with a store gets only its own sample, in memory.

In the code: shell/kvarts/modules/DesktopSnapshot.qml; widgets declare `preview` and `sample` (docs/WIDGETS.md, "Виджет в превью"); the switcher package reads `model.shots`; colours, settings and shadow come from WidgetColors, WidgetSettings and WidgetShadow, shared with the desktop.
The user asked for sticky edges to dock widgets to the screen and to one another, while keeping the freedom to push them partly or fully off screen. A widget's shadow sticks within 16 px; further away it follows the grid. Alt turns off both.

The grid is centred in the free area and stops a few pixels short of its sides, and places were kept in whole cells, so nothing could ever be flush. Places may now hold parts of a cell, and a place flagged as counted from the side stays flush on any resolution, as do widgets put against it.

In the code: `landing` and `anchored` in shell/kvarts/modules/widgetGrid.js, the `sx` / `sy` fields of `desktop.widgets`, tests/widgets/snap.qml.

## Tried and ruled out
- Live widgets on the cards: they would load the system, read personal data and keep running.
- Passing `preview` as an initial property of the loader: a widget without that property logs an error, so it is read from the parent instead.
- Taking the pictures inside the switcher's model: a grab needs an item standing in a shown window, so the window holds it and hands the model the addresses.

## Watch out
- A new widget that does nothing about `preview` is pictured as it is, with whatever real data it reads.
- The pictures are handed over beside the list of cards: putting them into the cards would rebuild every card each time one arrives.
- A widget left black in the preview may simply be that colour on the desktop too: a picture whose accent is nearly black makes the sound bars invisible.
- To check, open the editor's preset page or the switcher in the hidden session; presets.json written inside it is forgotten.
- Anything that reads or writes stored places must not round the cell values to integers.
- "The free area" is the screen without the panel; its sides are the ones that stick, not the physical ones under the panel.
- Sticking was tried with the fake pointer into a corner; widget-to-widget sticking is covered by the unit test only.
