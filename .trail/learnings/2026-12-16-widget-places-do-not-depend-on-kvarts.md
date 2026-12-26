---
title: "Widget places do not depend on the wallpaper's resolution; the reported jump on wallpaper change is not reproduced yet"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 2, tokens: 80661 }
id: l-a492903b
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/Widgets.qml
  - shell/kvarts/modules/Wallpaper.qml
  - shell/kvarts/modules/Depth.qml
---

## Decided
- No fix was made: the cause is unknown. Widget places are counted from the screen size and the panel only, in grid cells.

## Tried and ruled out
- Picture size as the cause: switching one monitor between pictures of three resolutions, with depth on and widgets behind the subject, left their places and sizes identical once settled.

## Watch out
- Not covered: changing the picture from Settings, a preset (it also restores saved widget places) or the slideshow, and any brief jump during the transition.
- A new subject cuts widgets behind it differently, which may look like a move (a guess).
In the code: geometry in shell/kvarts/modules/Widgets.qml (grid, rectOf). Measured by a temporary console.log in the installed copy under ~/.config/quickshell/kvarts, then restarting kvarts-slot@wallpaper.
