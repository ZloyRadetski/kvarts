---
title: "Widgets that animate the sound spectrum must time their own fall, because silence is reported only once"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 60428 }
id: l-4ce8e79d
scope: repo
status: active
src: agent
touches:
  - packages/widgets/soundbar/Main.qml
  - packages/panels/kvarts/Main.qml
  - shell/qml/Kvarts/Spectrum.qml
  - crates/kvarts-spectrum/src/main.rs
  - session/install.sh
---

## Decided
The audio helper sends one silent frame and then nothing, and when the sound server sends no data the shell zeroes the bands once after a moment. A widget that smooths values only when the bands change takes a single step down and freezes. The sound bar therefore runs its own short timer while nothing plays and its bars are not yet at rest; the timer stops afterwards, so an idle desktop is not redrawn.
In the code: packages/widgets/soundbar/Main.qml (Timer next to the Spectrum connection), shell/qml/Kvarts/Spectrum.qml, crates/kvarts-spectrum/src/main.rs (was_silent).

## Tried and ruled out
Nothing else was tried. Making the helper send silence all the time was not chosen: it says it once on purpose.

## Watch out
The fall itself was not checked by eye after the fix.
