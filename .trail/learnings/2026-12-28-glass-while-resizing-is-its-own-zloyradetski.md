---
title: "Glass while resizing is its own switch, and both glass switches sit in the section with their sliders"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 8, tokens: 107196 }
id: l-0793fcd7
scope: repo
status: active
src: agent
touches:
  - docs/CUSTOMIZING.md
  - docs/GLASS.md
  - i18n/ru.po
  - i18n/template.pot
  - kwin/motion/drag-glass.h
  - kwin/motion/kvarts-jelly.cpp
  - scripts/kvarts-kwinfx
  - settings/71-animations.toml
  - kwin/glass/liquid.h
  - tests/look/pointer.py
---

## Decided
The user wanted the glass of a dragged window for resizing too, with a switch. It is separate from the one for dragging, so either works alone; blur and colour are shared. Both switches moved into the section of those sliders, which is always shown (except with less transparency), because a section can only require all of its conditions, not either of two.

In the code: `anim.resize_glass`, `GlassResize` in kwinrc `[Effect-kvartsjelly]`, `glass_resize=` of `kvarts-kwinfx`, `when` in `schema.rs`.

## Tried and ruled out
Starting a resize in the hidden test session by pressing on the window's corner just inside its frame: the resize did not start and the picture looked as if the glass were broken. Pressing one pixel outside the side edge works.

## Watch out
While resizing, the buffers of the glass are made anew whenever the size changes. How smooth that is on large windows was not measured, nor were HDR, two screens and other scales checked.

In the code: `Backdrop::prepare` in `kwin/glass/liquid.h`; `tests/look/pointer.py drag`, with `KVARTS_LOOK_GLASS=1` and `KVARTS_LOOK_HOOK`.
