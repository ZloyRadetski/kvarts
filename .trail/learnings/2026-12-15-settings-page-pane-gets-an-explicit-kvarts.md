---
title: "Settings page pane gets an explicit width, because the layout left it at a fraction of the window"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 1222 }
id: l-f6eba333
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-settings/ui/app.slint
  - kwin/scripts/kvarts-wm/contents/code/main.js
---

## Decided
The content pane of the settings window has an explicit width (window minus sidebar), because otherwise the layout gave it only 492px in a 1280px window and the page was cut off at ~760px. Moved or resized windows are activated and raised by the KWin script, as the user asked.

## Tried and ruled out
Blaming an old installed build: the rebuild was identical, so the bug was in the source.

## Watch out
A debug Text showed window 1280, pane-w 1012, but the pane layout only 492 wide, though nothing set a max width. The cut was the same at different window sizes. Do not use `pkill -f` with a copy's name from the same shell: it kills the shell.

In the code: crates/kvarts-settings/ui/app.slint (pane VerticalLayout, `width: root.pane-w`), kwin/scripts/kvarts-wm/contents/code/main.js (watchResize).
