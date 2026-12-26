---
title: "The panel gives the keyboard back by activating the previous window, because dropping its own request is not enough"
author: Kvarts
date: 2026-12-26
branch: worktree-agent-ad14f6d41aba37c5c
cost: { minutes: 30, tokens: 311037 }
id: l-8305d77a
scope: repo
status: active
src: agent
touches:
  - settings/30-dock.toml
  - shell/qml/Kvarts/Controls/BarEditor.qml
  - shell/qml/Kvarts/Controls/CalendarPopup.qml
  - shell/qml/Kvarts/Controls/Player.qml
  - shell/qml/Kvarts/Controls/TaskMenu.qml
  - packages/panel-parts/brightness/Popup.qml
  - packages/panel-parts/brightness/i18n/ru.po
  - packages/panel-parts/proxy/Main.qml
  - packages/panels/classic/Main.qml
  - packages/panels/kvarts/Main.qml
---

## Decided
The panel takes the keyboard only after its shortcut. Esc (or the shortcut again) activates the window that had it, while the panel still asks for the keyboard; the panel stops asking once it has lost it.
## Tried and ruled out
Only setting the layer-shell keyboard focus back to none: KWin leaves the keyboard on the panel. Activating the window after that did not help either.
## Watch out
KWin counts the panel as an ordinary window (skip-taskbar), so while it holds the keyboard the window list names it as active. A virtual nested KWin sometimes segfaults at start, and a leftover daemon from an earlier run keeps the socket and makes activation look broken.
In the code: shell/qml/Kvarts/Controls/BarMenu.qml (take, release).
