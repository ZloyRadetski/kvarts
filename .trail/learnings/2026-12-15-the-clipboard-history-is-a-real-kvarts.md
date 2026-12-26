---
title: "The clipboard history is a real KWin window, because KWin keeps window mouse bindings from shell layers"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 20, tokens: 148206 }
id: l-b3274be4
scope: repo
status: active
replaces: l-47b5ac07
src: agent
touches:
  - kwin/scripts/kvarts-wm/contents/code/main.js
  - packages/clipboard/kvarts/Main.qml
  - shell/kvarts/shell.qml
  - shell/qml/Kvarts/Shell.qml
  - crates/kvarts-clipd/src/main.rs
  - slots.toml
  - settings/75-shortcuts.toml
  - shell/greeter/shell.qml
  - crates/kvarts-config/src/slots.rs
  - crates/kvarts-config/src/store.rs
---

## Decided
The clipboard history is a normal window (Quickshell FloatingWindow), because KWin consumes its own modifier + mouse button bindings over layer-shell surfaces, so the layer version never saw Super + right drag. As a real window, KWin moves, resizes, closes it and takes it to another screen with the user's own bindings, and nothing in the shell copies them. A KWin script finds it by its title and makes it frameless, keep-above, out of the taskbar and switcher, and places it on the pointer's screen where it was last left (per screen, in memory while KWin runs).
A slow copy is logged by the clipboard daemon, because the reported ~10 s picture delay could not be reproduced here (wl-copy, Spectacle: under 0.5 s).
A package declares an action (a shortcut field in its settings), the user picks the keys in Settings, and only that package hears it. Raw key or mouse events are not given to packages, because a third-party package that sees every press is a keylogger, and because KWin takes modifier + mouse bindings before a shell window sees them anyway. Move, resize and close stay with KWin, because only there do they follow the user's own bindings.
Popups (launcher, session menu, clipboard) are described as data in the slot list, because each new one otherwise meant edits in six places (protocol, supervisor, QML module, host, CLI, slot list).
slots.toml now drives the supervisor's slot list (process = true), the shell's hosts (shell.slots, place) and the popups (popup), because each new slot otherwise meant edits in six places. The wallpaper stays a named exception in shelld, because a [[slot]] entry for it would show up as a package gallery in Settings.

## Tried and ruled out
Reading kwinrc [MouseBindings] in the layer window and acting on them: the presses never arrive, since KWin eats them first; only Close worked, because KWin itself closed the surface.
Moving a layer window to another screen by changing its screen: the surface is rebuilt and the window jerks.
Testing a picture copy with a script-made GTK window: without focus its selection is not accepted, which looked like a 20 s delay but was the test.

## Watch out
The title "kvarts-clipboard" and the app id org.quickshell are what the script matches; a renamed title loses the frameless, above, placement behaviour.
The window closes when it loses focus (like a click beside it), only after it has been active once.
Push must read its stdin: wl-paste --watch writes the whole selection there.

In the code: packages/clipboard/kvarts/Main.qml (FloatingWindow, startSystemMove/startSystemResize), kwin/scripts/kvarts-wm/contents/code/main.js (isClip, setupClip, clipPlace), crates/kvarts-clipd/src/main.rs (push: stdin drain, slow-copy log in journalctl --user -u kvarts-clipd).
A package's action names must be namespaced to the package, otherwise one package can take another's shortcut (kvarts/launcher).

In the code: slots.toml (popup), crates/kvarts-proto (Toggle/Set), shell/qml/Kvarts/Shell.qml (popup, isOpen, toggle), settings/75-shortcuts.toml.
shell.qml keeps a built-in copy of the host table, because the slot processes must still come up when configd is down; a new process slot needs a line there too.
The greeter's layout listener (busctl monitor) is not restarted if it dies, and it was never run on the real login screen, because installing the greeter needs root.

In the code: slots.toml, crates/kvarts-config/src/slots.rs (Place, host_table, processes), crates/kvarts-shelld/src/main.rs (slot_names, WALLPAPER), shell/kvarts/shell.qml (defaultTable, Instantiator), shell/greeter/shell.qml.
