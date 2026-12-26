---
title: "The sound bar was heavy because of per-bar QML work, not the audio helper; it is drawn by one shader now, written in float only"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 12051 }
id: l-19f81beb
scope: repo
status: active
replaces: l-ae1b97b5
src: agent
touches:
  - packages/widgets/soundbar/bars.frag
  - packages/widgets/soundbar/bars.frag.qsb
  - Cargo.lock
  - crates/kvarts-spectrum/Cargo.toml
  - crates/kvarts-spectrum/src/main.rs
  - packages/widgets/soundbar/Main.qml
  - shell/qml/Kvarts/Spectrum.qml
---

## Decided
Measured first: the audio helper cost ~0.3% CPU, while the shell burned ~18% and the compositor ~11% with music playing. The cost was one rectangle per bar (up to 400) with several bindings each, rebuilt every frame, plus a CPU-drawn line. Now the whole widget is one quad drawn by a fragment shader from 64 band levels (16 vec4 uniforms); smoothing runs on 64 bands, not on bars. Result: ~4% and ~4%.
The helper sends 30 frames a second (not 50) and says silence once.

## Tried and ruled out
A shader with int index maths, arrays and loops: on this machine the driver compiles the GLSL ES 100 variant of the compiled shader (not 120 or 150). That variant has no int min/max, no dynamic array indexing and no implicit int to float casts, so it failed on screen ("Failed to compile shader" in the shell log) and the widget showed nothing. A first fix aimed at GLSL 120 did not help.

## Watch out
Write the shader with float maths only, no arrays and no loops with variable bounds. The max of bands per bar is computed in QML and sent as one slot per bar.
After editing the shader, recompile it by hand (the compiled file is committed), reinstall, and check the shell log for "Failed to compile shader". To see which variant fails, dump the compiled file with `qsb -d` and read the line the driver names.
In the code: packages/widgets/soundbar/bars.frag, bars.frag.qsb (`/usr/lib/qt6/bin/qsb --qt6 -o bars.frag.qsb bars.frag`), Main.qml push(); crates/kvarts-spectrum/src/main.rs HOP.
