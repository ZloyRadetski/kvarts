---
title: The taskbar hover card must not rely only on the icon saying the pointer left
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 2, tokens: 72489 }
id: l-7b4d5ed9
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
  - shell/qml/Kvarts/Controls/TaskTip.qml
  - packages/widgets/soundbar/Main.qml
  - session/install.sh
---

## Decided
The card also closes when the pointer is on neither the panel nor the card. The user saw hints and previews stay up after moving away, until a click on another window. The presumed cause is that an icon's own "left" gets lost when the icon moves from under the pointer (magnification) or is rebuilt.
After reinstalling a change to `packages/panels/kvarts/Main.qml` or `shell/qml/Kvarts/Controls/TaskTip.qml`, search the panel's log of the current run for load errors before saying it works. A running service proves nothing: it stays active when the panel file fails to load.

## Tried and ruled out
Relying on the focus change to close a stale card: it only helps after a click elsewhere.
Looking at the unit state and the first lines of the log: the load error was cut off, and a broken panel was reported as working. The user had to say it was gone.

## Watch out
The bug was not reproduced and the fix was not checked with a real pointer; the cause is inferred from the code. Moving from the icon to the card leaves the panel, so check that the card stays open there. Small hints of other panel parts still rely only on their own hover.

In the code: `onBar` in shell/qml/Kvarts/Controls/TaskTip.qml, fed by `barHover.hovered` in packages/panels/kvarts/Main.qml; BarTip.qml is unchanged.
QML reads a property whose name is "on" plus a capital letter as a signal handler, and the whole component then fails to load.

In the code: session/install.sh, then the journal of kvarts-slot@panel filtered by the current InvocationID for "unavailable|Cannot assign|TypeError|ReferenceError".
