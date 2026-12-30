---
title: "A window maximised while it still wobbles was drawn bent and cut off: the glide's copy of the window must be flat"
author: ZloyRadetski
date: 2026-12-30
branch: architecture
cost: { minutes: 5, tokens: 106071 }
id: l-78b9bf00
scope: repo
status: active
src: agent
touches:
  - kwin/motion/kvarts-jelly.cpp
  - kwin/stretch/contents/code/main.js
  - tests/look/shoot.sh
  - tests/look/pointer.py
---

## Decided
When a window changes size, the gliding effect takes a copy of its old picture and melts it into the new one. It does so outside of the normal painting of a screen, and the wobble effect bent that copy too: the bend was cut at the copy's edges and stayed frozen until the glide ended. The wobble effect now draws a window flat whenever no screen is being painted.

In the code: `m_painting` in `drawWindow`, `kwin/motion/kvarts-jelly.cpp`; the copy is `Effect.CrossFadePrevious` in `kwin/stretch/contents/code/main.js`.

## Tried and ruled out
Making the window flat at once when its size changes (done earlier) is not enough: the copy is taken just before the size changes.

## Watch out
A running KWin keeps the old plugin until the next login. In the hidden test session a scripted effect is found only if its folder is there before KWin starts; copied later, loading it just answers false.

In the code: `tests/look/shoot.sh` with `KVARTS_LOOK_HOOK` and `KVARTS_LOOK_GLASS=1`, `tests/look/pointer.py drag` to y = 0; copy `kwin/stretch` to `$XDG_DATA_HOME/kwin/effects/kvartsstretch` in `scripts/kvarts-dev` first.
