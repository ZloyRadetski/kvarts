---
title: Desktop widgets are moved and resized by the window mouse bindings only while the widget editor is open
author: ZloyRadetski
date: 2026-12-29
branch: architecture
cost: { minutes: 1, tokens: 1350 }
id: l-6797e4d1
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/Widgets.qml
---

## Decided
Outside the widget editor the window bindings leave widgets where they are, because the user found that holding Super they could drag and resize widgets on the plain desktop, and did not want that. Inside the editor the bindings work as before. Widgets that ask to be resizable by their own edges keep that outside the editor, because it is their own feature and not a window binding.

## Watch out
An earlier change had made the window bindings work on widgets everywhere; do not bring that back, because the user reported it as a problem.

In the code: the `targetAt` of the desktop `WindowDrag` in shell/kvarts/modules/Widgets.qml checks `desk.editing`.
