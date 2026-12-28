---
title: "A slider shows a tick only for a value that can be chosen, otherwise a solid track"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 5, tokens: 45830 }
id: l-6eaa4e41
scope: repo
status: active
src: agent
touches:
  - kwin/glass/kvarts-glass.cpp
  - packages/switchers/kvarts/Main.qml
  - packages/switchers/kvarts/i18n/ru.po
  - packages/switchers/kvarts/i18n/template.pot
---

## Decided
The user found the evenly spaced slider ticks distracting because they meant nothing, and chose meaningful ticks over removing them everywhere: one tick per step where the steps fit, a thin solid track for smooth or dense ranges.

## Tried and ruled out
- A ruler with ticks at a fixed spacing and every fifth one longer: it reads as a scale but matches no value.

## Watch out
- GTK cannot know the steps of a slider, so it always gets the solid track.
- A new slider has to say how many steps it has, or it is drawn solid.

In the code: the steps property of TickRuler (QML and Slint), notch of SliderCtl, drawSlider in the Qt style, part.slider gap in style.toml = closest two ticks may stand.
