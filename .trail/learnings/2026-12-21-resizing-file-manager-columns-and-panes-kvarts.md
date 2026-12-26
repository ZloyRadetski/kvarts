---
title: Resizing file manager columns and panes uses one shared drag handle and is not saved between sessions yet
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 23, tokens: 213326 }
id: l-27518028
scope: repo
status: active
src: agent
touches:
  - packages/file-pickers/kvarts/FileList.qml
  - shell/kvarts/modules/FileManagerWindow.qml
  - shell/qml/Kvarts/Controls/DragHandle.qml
  - shell/qml/Kvarts/Controls/qmldir
  - packages/README.md
  - qt/platformtheme/build.sh
  - qt/platformtheme/kvarts-theme.cpp
  - qt/platformtheme/kvarts-theme.json
  - scripts/kvarts-look
  - session/install.sh
---

## Decided
Column widths (Size, Modified) and the two-pane divider are dragged with one shared grip control, so resizing is not re-implemented per place. Widths live only in the open window.
The session sets QT_QPA_PLATFORMTHEME=kvarts: a thin plugin that forwards everything (palette, fonts, icons, style) to qt6ct and takes only the file dialog from Qt's xdg-desktop-portal theme. Reason: qt6ct has no native dialogs, so Telegram showed Qt's own "Look in:" dialog; the portal theme alone loses the Kvarts colours and icons. Qt takes only one theme, hence the wrapper.

## Tried and ruled out
Saving the widths through Config.set: settings keys are described by manifests, so new keys need entries in the settings files first. Left for the user to decide.
Switching to xdgdesktopportal alone: palette, font and icon theme fall back to defaults. Building the portal theme inside our constructor: the factory returns nothing for it. Building it when the first dialog opens: its FileChooser version arrives by an async D-Bus call, so it answers "no dialog" (nil helper). Poking its private fields: breaks on any Qt update.

## Watch out
The grip measures the mouse in window coordinates, because the handle itself moves while it is dragged. Not checked with a real pointer.

In the code: shell/qml/Kvarts/Controls/DragHandle.qml; packages/file-pickers/kvarts/FileList.qml (sizeW, dateW); shell/kvarts/modules/FileManagerWindow.qml (splitLeftW).
The portal theme asks the factory for "the" platform theme (our plugin again) and would recurse forever; the plugin hands it plain qt6ct while it is built. Uses private Qt API: rebuild after a Qt update (install.sh does). A running program keeps its old theme until the session is restarted.

In the code: qt/platformtheme/kvarts-theme.cpp, session/kvarts-session (falls back to qt6ct if the plugin is missing), session/install.sh.
