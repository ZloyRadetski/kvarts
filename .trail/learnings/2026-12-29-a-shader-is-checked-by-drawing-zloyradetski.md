---
title: A shader is checked by drawing a grid of its frames in a hidden nested compositor
author: ZloyRadetski
date: 2026-12-29
branch: architecture
cost: { minutes: 58, tokens: 595460 }
id: l-6418ae8d
scope: repo
status: active
src: agent
touches:
  - tests/look/shot.py
  - crates/kvarts-cutout/src/main.rs
  - docs/WIDGETS.md
  - shell/kvarts/modules/Wallpaper.qml
  - shell/kvarts/modules/Depth.qml
  - crates/kvarts-cutout/src/cut.rs
  - shell/kvarts/modules/WallpaperPic.qml
  - docs/ARCHITECTURE.md
  - i18n/ru.po
  - i18n/template.pot
---

## Decided
To look at a drawn effect, a small test page shows the real component many times at fixed moments, inside a throwaway compositor in the sandbox, and saves one picture of all of them. The whole shell is started only afterwards, to see that a real change goes through.

A shader path written as a bare file name is looked up next to the file that creates the component, not next to the component itself. It is resolved explicitly, so the component also works when used from another folder.
The volumetric parallax softens the depth map before the shader reads it: near things are grown over the far ones, then
the whole map is blurred. The subject cut-out, when widgets hide behind it, is drawn by the same shader with the same
map and the same push, so it never drifts apart from the wallpaper under it.

## Watch out
- Messages from the test page do not reach the output unless logging is forced to the error stream, so a broken page looks like an empty picture without any error.
- A socket left by an earlier test makes the wait for the compositor pass at once, and the program then fails to connect. Use a new socket name each run.
- Starting a bare session bus can start the Kvarts daemons on it, which apply the saved settings. Switch applying off as the development session script does.

In the code: shell/kvarts/modules/WallpaperFx.qml (Qt.resolvedUrl), scripts/kvarts-sandbox dbus-run-session, kwin_wayland --virtual --socket, QT_FORCE_STDERR_LOGGING=1, KVARTS_NO_APPLY=1; the whole shell: scripts/kvarts-dev virtual with KVARTS_DEV_HOOK and KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 for tests/look/shot.py.
- Look at a picture with a person in front of a far background, at full size, with the pointer in a corner.
- The push must stay inside the zoom margin of the parallax, or the edges of the picture show.

In the code: GROW and SOFTEN in crates/kvarts-cutout/src/depth.rs, shell/kvarts/modules/depth.frag,
`push` in shell/kvarts/modules/Widgets.qml. Maps are cached in ~/.cache/kvarts/cutout/depth, delete them after changing
those values.

## Tried and ruled out
- The raw map, or one only grown by a few pixels: the picture behind a sharp depth step is stretched into long streaks
  next to the head and shoulders, plainly seen on a flat illustration. Blur alone leaves a torn rim.
- Judging the effect from one test frame of a landscape: it has no hard near/far step and hides the problem.
