---
title: "The clipboard window keeps its own screen, because shelld snapshots rewrite the shared output"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 1444 }
id: l-72357d8a
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Shell.qml
  - shell/kvarts/shell.qml
  - packages/clipboard/kvarts/Main.qml
---

## Decided
The clipboard window follows its own screen (Shell.clipOutput), because the shared Shell.output is rewritten by every shelld snapshot. It is taken from the snapshot's output only when the clipboard opens, and then changed only by the window when it is dragged to another screen.

## Tried and ruled out
Setting Shell.output from the window when it is dragged: it failed because every later shelld snapshot (the launcher opening or closing, the clipboard closing) carries the output of the last shortcut and pulled the window back to the old screen.

## Watch out
Super + right drag must resize, not move, because KWin's own binding (kwinrc MouseBindings CommandAll3 = Resize) does that for windows and the user expects the same here.
A reported copy delay is not in kvarts-clipd itself: copy-to-history measured about 20 ms and pick-to-clipboard about 50 ms with wl-copy.

In the code: shell/qml/Kvarts/Shell.qml (clipOutput), shell/kvarts/shell.qml (clipboard host Binding), packages/clipboard/kvarts/Main.qml (settle, resizeStart/resizeMove).
