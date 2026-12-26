---
title: "A drag is invisible to hover handlers, so anything that stays open on hover needs a drop area too"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 14, tokens: 110481 }
id: l-29d518b0
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
---

## Decided
"Hold a dragged thing over it and it opens" is one shared control, not code inside the taskbar, because previews, tray or folders can use it. A drop on a task icon is refused, so the source never thinks its file was moved.

In the code: DragHover in Kvarts.Controls, Windows.raiseGroup (never minimizes, unlike a click). The panel's `hovered`, TaskTip's `onCard` and `pointerOnBar` all have to include the drag flags, or the bar hides or the card closes mid-drag. A floating auto-hidden bar also needs the gap between the screen edge and the bar in its input mask.

## Watch out
The VM screen is 1677x1041 and QEMU screendump comes out sheared by about y/3 pixels per row, so coordinates read off a screenshot miss. Shift rows back before reading. QMP absolute input itself is accurate.
In the VM an auto-hidden bar did not come out for a plain mouse at the screen edge, also with the code from before this change. Cause unknown, not checked on the host.
