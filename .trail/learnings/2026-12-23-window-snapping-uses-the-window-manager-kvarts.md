---
title: "Window snapping uses the window manager's own zones; the steps of Super + arrows are ours"
author: Kvarts
date: 2026-12-23
branch: architecture
cost: { minutes: 30, tokens: 308547 }
id: l-f01b9c97
scope: repo
status: active
src: agent
touches:
  - kwin/mouse/kvarts-mouse.cpp
  - settings/66-windows.toml
  - crates/kvarts-configd/src/main.rs
  - crates/kvarts-filed/src/main.rs
  - crates/kvarts-ipc/src/lib.rs
  - crates/kvarts-wmd/src/main.rs
---

## Decided
Window snapping stays on KWin's own quick tiles: they already have gaps (padding), a shared border and one preview for dragging to every edge. The steps of Super + arrows (Up twice = whole screen, opposite arrow = old size) are ours, in the mouse effect, because it knows the window under the pointer. The user wanted the arrows to do exactly what dragging to an edge does, with the same preview.
A new build of our mouse effect normally starts working at the next login. It can be swapped into a running window manager without closing apps, but only under a temporary new name, and only after the user agrees, because a crash there may close every app. Not yet done on a real session, only in a nested test one (10 of 10 swaps survived).
A daemon now refuses to start when another live one already answers on its socket, unless it is the session's own systemd service. The user's file manager had stopped opening: nested test sessions started our daemons through their own message bus, and those shared the runtime folder and silently took over the sockets of the real session. 58 such leftovers were running.

The mouse effect was swapped into the user's running session under a temporary name, with their consent: the window manager stayed up and all 22 shortcuts were kept.

## Tried and ruled out
Per-edge actions and the trigger distance are not offered: KWin has them fixed in code (20 px at the sides, 5 px at the top).
Replacing the file and loading the effect again under the same name: the old code keeps running from memory.

## Watch out
KWin resets the zone sizes to halves whenever the last window leaves them, also in the middle of moving a window between two zones, so the chosen sizes are put back after each step. A test KWin gives Super + arrows to its own actions unless kglobalshortcutsrc binds the "Pointer" ones, and then Up twice seems broken. The running KWin keeps the old effect until the next login.

In the code: kwin/mouse/kvarts-mouse.cpp step(), prepareTiles(); settings/66-windows.toml wm.snap_*; kwinrc [Effect-kvartsmouse], [Windows] ElectricBorder*.
The swap lost the saved Super + Up binding in about half of the runs, so back up the shortcuts first, compare after, and put the lost ones back. Settings that address the effect by its usual name may not reach the temporary one (not tested). Remove the temporary file right after loading, so the next login does not find two copies.

In the code: org.kde.KWin /Effects unloadEffect kvartsmouse, copy kvartsmouse.so to a new name, loadEffect <new name>; restore keys with org.kde.KGlobalAccel.setForeignShortcutKeys; a full KWin reconfigure did not bring the old effect back.
Give a nested test session its own runtime folder, and check for leftover daemons after it. The command that opens the file manager reports success even when nobody shows a window, so look at the windows, not the exit code.

In the code: kvarts_ipc::ensure_free (called by configd, filed, wmd and listen); KVARTS_RUNTIME_DIR, as scripts/kvarts-dev sets it.
