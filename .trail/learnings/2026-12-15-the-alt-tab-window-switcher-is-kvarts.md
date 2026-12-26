---
title: "The Alt+Tab window switcher is not in the repo, it lives only in the user's KWin folder; the desktop selection frame is drawn in its own top layer"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 46219 }
id: l-574b911c
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/DesktopSelection.qml
  - shell/kvarts/modules/Wallpaper.qml
---

## Decided
The selection frame on the empty desktop is drawn in a separate top layer (above widgets and the cut-out subject), while the mouse area that catches the press stays below the widgets, so a press on a widget still belongs to the widget.
The Alt+Tab switcher is a KWin tabbox QML package that only exists in the user's home folder. Middle-click and key close were added there.

## Watch out
Nothing in git or install.sh ships the switcher, so a fresh install gets KWin's default one. The subject picture is inside the widgets item (z 11 in the wallpaper), so any overlay must have z above 11.

In the code:
- shell/kvarts/modules/DesktopSelection.qml (frameHost), shell/kvarts/modules/Wallpaper.qml (selectionTop, z 20)
- ~/.local/share/kwin/tabbox/kvarts/contents/ui/main.qml (acceptedButtons, Delete/Q close); needs KWin restart
