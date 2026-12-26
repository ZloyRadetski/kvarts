---
title: "Presets must reach widgets already on the desktop, and also put default widget settings back"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 73171 }
id: l-4bbe2d3b
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/WidgetStore.qml
---

## Decided
- A widget file or preset list that another part of the shell writes must be re-read with blocking on every reload, not only on the first load. Without that the text read right after a reload is still the old one, so a live widget stayed one preset behind and could write the old settings back.
- A preset records an empty set of options for a widget left at its defaults, so applying it undoes later changes.
In the code: blockAllReads on FileView in shell/kvarts/modules/WidgetStore.qml and Presets.qml; optionsOf in Presets.qml.

## Watch out
- Presets saved before this hold nothing for widgets that were at their defaults; they must be saved over to reset those.
- Reproduced and checked with a headless quickshell (QT_QPA_PLATFORM=offscreen, temporary XDG_DATA_HOME) with one live store and a second one writing; not clicked through on the real desktop.
