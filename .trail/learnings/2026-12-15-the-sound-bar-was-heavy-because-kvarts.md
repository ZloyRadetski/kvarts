---
title: "The sound bar was heavy because of per-bar QML work, not the audio helper; it is drawn by one shader now"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 5, tokens: 77685 }
id: l-ae1b97b5
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-spectrum/Cargo.toml
  - crates/kvarts-spectrum/src/main.rs
  - packages/widgets/soundbar/Main.qml
  - packages/widgets/soundbar/bars.frag
  - packages/widgets/soundbar/bars.frag.qsb
  - shell/qml/Kvarts/Spectrum.qml
---

## Decided
Measured first: the audio helper cost ~0.3% CPU, while the shell burned ~18% and the compositor ~11% with music playing. The cost was one rectangle per bar (up to 400) with several bindings each, rebuilt every frame, plus a CPU-drawn line. Now the whole widget is one quad drawn by a fragment shader from 64 band levels (16 vec4 uniforms); smoothing runs on 64 bands, not on bars. Result: ~4% and ~4%.
The helper sends 30 frames a second (not 50) and says silence once.

## Tried and ruled out
Compiling the shader with qsb defaults and using GLSL 440 features: the driver picked the GLSL 120 variant and rejected bit operations, array assignment, dynamic array indexing and implicit int/float casts. Fixed by avoiding arrays and loops in the shader; the max of bands per bar is computed in QML and sent as one slot per bar.

## Watch out
After editing the shader, recompile it by hand (the compiled file is committed) and check the shell log for "Failed to compile shader" — a bad shader fails silently on screen.
In the code: packages/widgets/soundbar/bars.frag, bars.frag.qsb (`/usr/lib/qt6/bin/qsb --qt6 -o bars.frag.qsb bars.frag`), Main.qml push(); crates/kvarts-spectrum/src/main.rs HOP.
