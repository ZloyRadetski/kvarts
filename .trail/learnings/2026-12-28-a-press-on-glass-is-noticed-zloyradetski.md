---
title: "A press on glass is noticed by one catcher over the whole window, not by the glass plate under the button"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
id: l-728848b0
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/style.rs
  - docs/GLASS-PARITY.md
  - docs/RICE-GUIDE.md
  - docs/facet/liquid-glass.md
  - rices/kvarts/style.toml
  - rices/liquid-glass/style.toml
  - shell/qml/Kvarts/Controls/GlassPlate.qml
  - shell/qml/Kvarts/Controls/Press.qml
  - shell/qml/Kvarts/Controls/Surface.qml
  - shell/qml/Kvarts/Controls/qmldir
---

## Decided
The light under a press on glass needs to know where any press lands. Each window that has glowing glass gets one
passive item on top of everything, which only looks at the press and tells every plate of that window where it was.
Buttons swell instead of shrinking only where they already shrank; the clock and the launcher filters never did.

## Tried and ruled out
A catcher inside the plate itself, even drawn over its own children: what lies on a plate is usually its sibling,
takes the press for itself, and the catcher below never hears of it. Some presses worked, which hid the cause.

## Watch out
- In the hidden test session the launcher's log lines stay in a buffer and are lost when it ends: an empty log there
  proves nothing. Read the shell's own log files from inside the test script before the session ends.
- A screenshot of a held button that waits for still frames is taken after the button is let go: ask for one frame.
- Several copies of the repository that share one build folder overwrite each other's daemons: a new style key then
  is "not known here". Copy the binaries aside right after building.

In the code: `Glass.watch` and `Glass.touched` in shell/qml/Kvarts/Glass.qml, Controls/PressLight.qml,
`quickshell log $XDG_RUNTIME_DIR/quickshell/by-id/*/log.qslog` in a KVARTS_LOOK_HOOK script, `shot name 1`,
tests/look/shoot.sh KVARTS_BIN.
