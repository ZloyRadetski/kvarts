---
title: "Switches and choice rows can be pulled by hand in every look, and a pull is told apart from a click"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 56, tokens: 260154 }
id: l-0274d7d6
scope: repo
status: active
src: agent
touches:
  - kwin/stretch/contents/code/main.js
  - kwin/motion/jelly.h
  - kwin/motion/kvarts-jelly.cpp
  - kwin/motion/test.cpp
  - kwin/glass/kvarts-glass.cpp
  - shell/qml/Kvarts/Controls/ThumbDrag.qml
  - crates/kvarts-ui/ui/kit.slint
  - shell/qml/Kvarts/Controls/Segmented.qml
  - shell/qml/Kvarts/Controls/Toggle.qml
  - shell/qml/Kvarts/Controls/SlidePlate.qml
---

## Decided
The user asked that on/off switches and segmented choices can be grabbed and dragged, whatever the theme. In the shell one shared element does the telling apart (click, or a pull past 4 px), and both controls use it. A pulled value is held for a moment while its owner answers late, so the knob does not jump back.

## Tried and ruled out
Relying on the click signal of the settings window toolkit: it still fires after a drag, so the control must remember that it was pulled and ignore that click.

## Watch out
While the plate is carried, the other choices must not answer the pointer with a hover look. The settings window writes nothing until Save, so an unchanged settings file is not a sign that a control failed.

In the code: shell/qml/Kvarts/Controls/ThumbDrag.qml, Toggle.qml, Segmented.qml; crates/kvarts-ui/ui/kit.slint (ToggleCtl, Segmented). A theme that draws its own switch gets `position` (0..1) in `[part.toggle]`.
