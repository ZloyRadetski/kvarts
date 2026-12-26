---
title: Panel popups can be screenshotted in a hidden nested session only with their pointer grab turned off
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 7, tokens: 165039 }
id: l-37f7a377
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
---

## Decided
To check menus, hints and the calendar without a person clicking, run a throwaway Quickshell config inside the hidden dev session, open each popup from a timer and grab its background item to a picture.
The panel process keeps track of which menu is up and closes it before showing another. A menu pinned by the user stays.

## Tried and ruled out
Opening a menu as it is: a popup that grabs the pointer never appears, because Wayland wants real input first. Grabbing the popup window's first child gets the zero-sized animation helper, not the card.
Relying on the popup grab to close the old menu: a click on the panel belongs to the same program, so the old one stays and the new one is placed relative to it, far from its icon.

## Watch out
The tray needs a real status-notifier item; a small gi script with a dbusmenu is enough. Register it after the shell is up, or there is no watcher yet.

In the code: scripts/kvarts-dev virtual with KVARTS_DEV_HOOK; set grabFocus = false (PanelPopup: pinned = true); grab the Surface child of contentItem.
Opening two popups from a timer in a hidden session does not show this; it needs real clicks, seen in the VM.
The taskbar app menu already uses the name "pinned" for a pinned app, so the flag that keeps a menu up has another name; declaring it twice stopped the whole panel from loading.

In the code: `take` and `keepOpen` in `shell/qml/Kvarts/Controls/Popups.qml`; `ContextMenu.qml`, `PanelPopup.qml`, `TaskMenu.qml` call it.
