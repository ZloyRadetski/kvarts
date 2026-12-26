---
title: "The sound bar stops listening and drawing while a window covers it; the desktop host tells it, and the slot needs windows.read"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 16, tokens: 105674 }
id: l-43fc1cb7
scope: repo
status: active
replaces: l-19f81beb
src: agent
touches:
  - shell/kvarts/modules/Widgets.qml
  - packages/widgets/soundbar/Main.qml
---

## Decided
Profiling the desktop slot with QSG_RENDER_TIMING showed the sound bar costs ~36 full-surface commits a second (each swap waits one vsync at 200 Hz), not CPU or GPU load; kwin blur made no measurable difference. So the lever is doing nothing when nobody sees it, which is most of the time (browser, game on top). The host (Widgets.qml) computes `covered` (a non-minimized window of the same output fully contains the widget) and sets it on any widget that declares a `covered` property; the sound bar then drops its Spectrum watch (the helper exits) and hides its shader. The widget also goes quiet when its own `visible` is false: the widget drawer keeps live previews of every widget, and two such previews kept the helper running all the time.
The one-shader drawing and float-only shader from the earlier note still stand (the driver compiles the GLSL ES 100 variant: no int min/max, no arrays).

## Tried and ruled out
Working out `covered` inside the widget: the slot then sees no windows and Window.window is null there. A slot only gets what its packages declare (grants.json), and the wallpaper slot got only audio.listen from this widget, so the window list arrived empty. Fix: the manifest declares windows.read.

## Watch out
Hot reload does not pick up edits to the installed copy; restart the slot (`systemctl --user restart kvarts-slot@wallpaper.service`). console.log is not shown, console.warn is. Unset QSG_RENDER_TIMING afterwards (`systemctl --user unset-environment`).
In the code: shell/kvarts/modules/Widgets.qml (covered), packages/widgets/soundbar/Main.qml (quiet, sync), kvarts.toml (windows.read).
