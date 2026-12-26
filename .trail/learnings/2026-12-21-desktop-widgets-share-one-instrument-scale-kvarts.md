---
title: "Desktop widgets share one instrument-scale look built from common controls, not drawn separately in each widget"
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 17, tokens: 312884 }
id: l-03cd75d1
scope: repo
status: active
src: agent
touches:
  - docs/WIDGETS.md
---

## Decided
The user said the first widgets were too simple and not in the Ryoku-like style. The look chosen is an instrument scale: ticks, hairlines, very large digits, small capital heads, inversion for the selected thing, red only for "now" and danger. The parts are shared controls, so a new widget only arranges them.
Weather and other internet widgets were left out: they need one shared way to reach the internet with a permission, not a request inside a widget.
In the code: WidgetCard with title/note, Figure, TickRing, TickScale, CellGrid, SpeedGraph.limit in Kvarts.Controls; history, temperature and network speed in SystemLoad. The list is in docs/WIDGETS.md.

## Tried and ruled out
Finding the processor's temperature sensor with a recursive search through /sys/class/hwmon: it follows links in circles and printed 45 MB of warnings. A plain glob over hwmon*/name is used.
Asking monitors for brightness when the controls widget appears: the service already does it when screens change, and DDC stalls drawing.

## Watch out
A widget's root is an Item, so a property named `left` fails with "Cannot override FINAL property" and the widget does not load; the package check does not see it, only a real load does.
Sliders over a list of monitors must be made by index, or a new list takes the slider away in the middle of a drag.
`kvarts-i18n update` also pulls in about a hundred untranslated strings from other parts; that backlog was left out of the widget commit.
