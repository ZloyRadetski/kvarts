---
title: "Shell windows take their mouse bindings from KWin's settings, never hard-coded"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 17634 }
id: l-47b5ac07
scope: repo
status: active
replaces: l-72357d8a
src: agent
touches:
  - packages/clipboard/kvarts/Main.qml
  - shell/qml/Kvarts/Shell.qml
  - shell/kvarts/shell.qml
---

## Decided
The clipboard window does what KWin's window mouse bindings say (modifier + left/middle/right button: Move, Resize, Close), because the user wants it to behave like their own configured windows; it reads them from kwinrc and re-reads on change, with KWin's defaults where the file is silent.
It keeps its own screen (Shell.clipOutput), taken only when it opens, because every shelld snapshot rewrites the shared Shell.output and pulled a dragged window back.

## Tried and ruled out
Hard-coding Super + left drag = move and Super + right drag = resize: the user rejected it, since their bindings (e.g. middle = Close) can differ.
Setting Shell.output when the window is dragged to another screen: later snapshots overwrote it.

## Watch out
kwinrc stores only non-default values: CommandAllKey defaults to Meta, CommandAll1 to Move, CommandAll2 to "Toggle raise and lower", CommandAll3 to Resize. Qt button values: left 1, right 2, middle 4.
Copy-to-history (~20 ms) and pick-to-clipboard (~50 ms) were measured fast, so a reported copy delay is not in kvarts-clipd itself.

In the code: packages/clipboard/kvarts/Main.qml (binds, FileView kwinrc, the z:10 MouseArea), shell/qml/Kvarts/Shell.qml (clipOutput), shell/kvarts/shell.qml (clipboard host Binding).
