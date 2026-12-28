---
title: "A plate of glass painted thin with nothing blurred under it: a shader that did not compile, or a window the effect gave a solid material"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 19, tokens: 356184 }
id: l-47c6acfc
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/glass.frag
  - kwin/glass/liquid.h
  - kwin/glass/kvarts-glass.cpp
  - crates/kvarts-config/tests/one_look.rs
  - tests/look/shoot.sh
  - kwin/glass/shell-window.h
  - kwin/motion/kvarts-jelly.cpp
  - shell/qml/Kvarts/Controls/OsdPopup.qml
  - kwin/motion/drag-glass.h
---

## Decided
Two separate causes gave the same picture (desktop menu and clipboard history looked see-through and sharp in Liquid Glass).
Inside our own windows (over the wallpaper, the lock screen) the shell draws the glass itself; that shader used an integer modulo, which GLSL 1.20 does not have, so on OpenGL it compiled to nothing while the plate stayed thin.
Behind ordinary windows and popups the window manager draws it, and it took the material by the kind of window (solid in this rice), not the glass the card asked for. The shell asks for blur only under glass, so the effect now falls back to the glass of a menu.
The clipboard history turned into a sharp rectangle with a doubled picture when dragged: "glass while dragging" takes a window's whole frame for its background, and a shell window is a rounded card with clear corners. The shell's windows are now left out of it. With a plate of glass under them they also stay stiff, because that plate is drawn flat and would not bend with the window.
The volume and layout indicator had a plain blur instead of glass: its layer window named no layer, so the glass effect did not take it and the window manager's stock blur did. A test now asks every layer window of the shell for a name.

## Watch out
A shader that fails to compile raises nothing visible: only the slot's log says so. Check the log of the hidden session for it.
The hidden session does not start the clipboard's process: start that slot by hand, and read the effect's debug output, because its window is not in the screenshot.
A running window manager keeps the old effect library until the next login.

In the code: shell/qml/Kvarts/Controls/glass.frag and kwin/glass/liquid.h (shared text; rebuild the .qsb and copy to packages/greeter/kvarts), kwin/glass/kvarts-glass.cpp update(), test in crates/kvarts-config/tests/one_look.rs. Hidden session with real glass: KVARTS_LOOK_GLASS=1 KVARTS_LOOK_RICE=rices/liquid-glass tests/look/shoot.sh.
The hidden session can show this: build with KVARTS_LOOK_GLASS=1, turn the Glass keys of kvartsjelly on in kwinrc and reload the effect, then pointer.py drag from the window's title (not the search field). The clipboard is left out of screenshots, so the window script has to be patched for the run and put back. A red frame around it there is a stale system effect of the test machine, not ours.

In the code: kwin/glass/shell-window.h (ofShell), kwin/motion/kvarts-jelly.cpp begin(), shell/qml/Kvarts/Controls/OsdPopup.qml namespace, crates/kvarts-config/tests/one_look.rs layers_of_the_shell_have_names.

## Tried and ruled out
Bending the plate with the wobble: the glass effect draws flat rectangles, it would need a mesh of its own.
