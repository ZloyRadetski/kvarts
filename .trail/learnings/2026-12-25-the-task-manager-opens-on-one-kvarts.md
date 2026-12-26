---
title: "The task manager opens on one sentence and a map of programs, not on a table"
author: Kvarts
date: 2026-12-25
branch: taskmgr-now
cost: { minutes: 43, tokens: 387084 }
id: l-b49eea4a
scope: repo
status: active
src: agent
touches:
  - docs/WIDGETS.md
  - shell/kvarts/modules/WidgetEditor.qml
  - shell/kvarts/modules/Widgets.qml
  - shell/kvarts/modules/widgetGrid.js
  - shell/qml/Kvarts/Controls/Cut.qml
  - packaging/arch/PKGBUILD
  - scripts/kvarts-look
  - settings/68-cursors.toml
  - themes/default.toml
  - crates/kvarts-taskmgr/src/now.rs
---

## Decided
The first page answers "what is going on and who is to blame": a plain sentence, a map of programs (size = share of memory or load, lighter = busier), and a line of the last five minutes that takes the whole page back in time. Tables stay one tab away. The user wanted features that evoke emotion, not merely useful ones, by Apple's design principles.
After ending a program the page says how much memory it held and offers to open it again: recovery instead of one more question before the act.
The map is laid out anew only when a share changes by a fifth; otherwise pieces run from under the pointer.
The history lives in the window's memory only and is never written to disk.

## Tried and ruled out
Free memory drawn to scale: with a lot of it free the programs become too small to read. It is cut, and a drawing's break line says so.
Watching a nested sandbox session for a real picture: it has its own process list. Run the window from outside against the nested session's Wayland socket to see real programs; try ending and freezing only inside.

## Watch out
In a sandbox the second process is taken for the kernel's threads, so programs started under it vanish from the map; start them detached.
The build folder on the shared hard disk makes links take minutes while another build runs; a target folder on the SSD does not.

In the code: crates/kvarts-taskmgr/src/now.rs, crates/kvarts-taskmgr/ui/now.slint, docs/TASKMGR.md.
