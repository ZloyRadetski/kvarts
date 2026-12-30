---
title: "The login screen glitches to black and the desktop opens out of the dark, instead of one picture carried across"
author: ZloyRadetski
date: 2026-12-29
branch: architecture
cost: { minutes: 24, tokens: 393630 }
id: l-6fb5a6cb
scope: repo
status: active
src: agent
---

## Decided
The user chose this on 2026-12-30: after the right password the login screen breaks up and goes black, and once the window manager is up the desktop opens out of the black (a circle by default). The black is honest: nothing can be drawn while one window manager leaves and the next one starts, so the gap is part of the picture now. The earlier way, where the login screen fades into the wallpaper, stays as a choice.
One marker decides whether a start is a login, so a restart of the shell in the middle of work never plays the opening.

## Tried and ruled out
Starting the movement right away: the graphics driver compiles the big picture-change shader for up to 0.6 s the first time, the clock runs on meanwhile, and the whole glitch was over before its first frame. The login screen always has an empty shader cache. So it uses a small shader with only its own effects, and both sides start moving only after frames have really been shown.
Starting the session on a fixed timer: it could cut the glitch off. The session now starts when the screen is black, with a longer timer as a fallback.

## Watch out
In a nested test session the shell service refuses "alive" from anything outside the real service units, so the panel always comes about 6 s late there; that is the test, not a bug.
The login screen part changes only after the user applies the login screen again, and the first login after an install may have no opening, because the marker is written by the desktop itself.
In the code: Opening.qml, PictureChange.qml (property drawn, quick), change.frag built twice (-DGLITCH), kwin/curtain, ~/.cache/kvarts/curtain/dark, $XDG_RUNTIME_DIR/kvarts/opening.
