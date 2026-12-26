---
title: "Dragging from the empty part of a desktop widget starts the desktop selection; only the widget's own buttons and fields keep the press"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 0 }
id: l-2f1a5a6f
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/Widgets.qml
  - shell/kvarts/modules/DesktopSelection.qml
---

## Decided
A press on a desktop widget that no control of the widget takes goes through to the desktop selection, because the user reported it as a bug that a selection could not be started over a widget. This narrows the earlier rule that a press on a widget belongs to the widget.

## Tried and ruled out
A blank full-size mouse area under every widget's content: ruled out because it swallowed the press, so the selection area below never got it.

## Watch out
A widget whose own area takes the left button everywhere (the note is all text field) still keeps the drag, because dragging there selects its text.

In the code:
- shell/kvarts/modules/Widgets.qml (widget delegate), shell/kvarts/modules/DesktopSelection.qml
