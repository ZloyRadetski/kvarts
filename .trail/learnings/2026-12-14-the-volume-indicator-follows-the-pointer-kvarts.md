---
title: "The volume indicator follows the pointer's screen because the window script reports every screen change"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 3, tokens: 106698 }
id: l-9bf6414d
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/shell.qml
  - packages/panels/kvarts/Main.qml
---

## Decided
- The indicator appears on the screen under the pointer. The window script reports the screen only when it changes, so it also works for changes that no Kvarts shortcut caused (layout switch, volume changed with the mouse).
- Message boxes of Qt programs look like the shell's cards: no icons, capital button labels, the default one filled.
Icons for anything on the panel (`packages/panels/kvarts/Main.qml` and its applets) are picked by names that exist in Breeze (for Bluetooth: network-bluetooth-activated-symbolic / -inactive-symbolic).

## Tried and ruled out
- Using the screen carried by the shortcut event: it only covers media keys.
- Removing button icons when the style polishes the widget: the program sets them again later, so they are dropped at draw time.
The freedesktop names bluetooth-active-symbolic / bluetooth-disabled-symbolic: the desktop's icon theme (Papirus-Dark) has them, but the slot processes run with QS_ICON_THEME=breeze, so the applet took its place on the bar and drew nothing, with no warning in the journal.

## Watch out
- Running programs keep the old style plugin until restarted.

In the code: kwin/scripts/kvarts-wm (pointerMoved), crates/kvarts-wmd (pointer), shell/qml/Kvarts/Osd.qml (output), shell/kvarts/shell.qml, qt/style/kvarts-style.cpp.
An empty gap on the panel means a missing icon name. Check the name in /usr/share/icons/breeze.
Restarting kvarts-slot@panel several times within seconds hits the systemd start limit and leaves the user without a panel: run `systemctl --user reset-failed` before restarting.
