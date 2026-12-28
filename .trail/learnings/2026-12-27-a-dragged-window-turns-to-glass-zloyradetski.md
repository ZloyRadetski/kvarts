---
title: "A dragged window turns to glass inside the wobble effect, and its background is found by colour"
author: ZloyRadetski
date: 2026-12-27
branch: architecture
cost: { minutes: 97, tokens: 669638 }
id: l-217f220f
scope: repo
status: active
src: agent
touches:
  - tests/look/pointer.py
  - THIRD-PARTY.md
  - crates/kvarts-config/src/theme.rs
  - crates/kvarts-config/tests/one_look.rs
  - docs/CUSTOMIZING.md
  - docs/GLASS.md
  - i18n/ru.po
  - i18n/template.pot
  - kwin/glass/build.sh
  - kwin/glass/kvarts-glass.cpp
---

## Decided
The user wanted the background of a window to become liquid glass while it is dragged, with a switch. It is part of the wobble effect, because only one effect may hold a window's picture; the wobble can be off while the glass is on. A program does not tell what its background is, so the commonest flat colours of the window are read once when it is taken, and only those become glass. The glass maths moved into one shared file, so the shell's glass and this one cannot drift apart.
A plate of a segmented switch that one can see through is a window onto a second, bright row of the same words; the ordinary words are drawn only beside it. On its way the plate stretches like a drop. What is held (knob of a switch, thumb of a slider) is dense at rest and turns into a clear lens while pressed. All of it is asked for by style keys that every rice has, off by default.
The folder is a solid thing in two tones with paper in it. The user disliked the outlined folder with ticks and a dotted picture, in the standard look too.

In the code: `lens` in `[part.toggle]`, `[part.slider]`, `[part.tabs]`; `knob_width`; thumb `pill`; `[part.folder]`; `Lens.qml`, `Knob.qml`, `FolderShape.qml`; `Glint` in `kit.slint`.

## Tried and ruled out
Dividing by the distance to pure black or white when telling text from background: on near-black and near-white windows fields of almost the same colour stayed solid patches. The distance now has a floor. Holding the glass back only half way towards the window's own brightness: a white window over a dark desktop went grey and its text was hard to read.
The gliding plate with its own copy of the word works only when it is opaque: with a pale plate the words it passes show through and double.
Asking for the place of the chosen part by mapping the part itself: it is shrunk while pressed, so the plate stops a few pixels off. Its parent is asked.

## Watch out
A KWin that is already running most likely keeps the old plugin until the next login. The hidden test session has a near-black wallpaper where glass is barely visible: use a bright one with lines. Not checked: HDR, two screens, other scales, the time it takes.

In the code: `kwin/motion/drag-glass.h`, `kwin/motion/backs.h`, `kwin/glass/liquid.h`, `tests/look/pointer.py drag`, `anim.drag_glass`.
A new `[anim]` table appended to a config that has one makes the file unreadable and the standard look comes back without a word in the picture.
Every hidden test session keeps about 160 MB in the runtime folder (memory); some twenty of them fill it, and then checks report every picture as missing. Remove your own sessions after use.
