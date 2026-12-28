---
title: "The window manager crashed in our glass effect while a window was being destroyed: a handler must first check the window is still there"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 38, tokens: 203674 }
id: l-19aff494
scope: repo
status: active
replaces: l-1c6beae7
src: agent
touches:
  - kwin/glass/kvarts-glass.cpp
  - packages/switchers/kvarts/Main.qml
  - crates/kvarts-config/src/style.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-ui/ui/kit.slint
  - gtk/parts.css
  - qt/style/kvarts-style.cpp
  - rices/kvarts/style.toml
  - shell/kvarts/modules/WidgetOptions.qml
  - shell/qml/Kvarts/Controls/LevelSlider.qml
---

## Decided
Fixed in two ways. A handler connected to a window's own signals checks that the effect's view of that window still
exists before asking it anything, and forgetting a window also disconnects everything the effect listens to on it.
KWin reports damage while it is taking a window apart, after the effect's view of it may already be freed. The check
inside the handler holds whatever order KWin destroys things in; disconnecting on the "window deleted" notice alone
does not, because KWin also has a path that deletes an X11 window without sending that notice (seen in its sources,
not proven to be the path of this crash).
After a change to the switcher, read the journal for the test session's path as well as its own log: the hidden session
throws away the window manager's error output, so a clean session log says nothing about the switcher.

The frame of the choice now reads one value that the layout writes, instead of working it out from the list of places
and the current index. Working it out logged a binding loop on every move after an unrelated block under the row was
removed.

## Tried and ruled out
- Reproducing it in the hidden session: opening and closing Wayland and X11 windows, even with freed memory scrubbed,
  never made the old plugin crash and never showed damage arriving after the window was forgotten. So the fix is
  reasoned from the crash stack and KWin's sources, not proven by a failing test.
- Finding the loop in the new parts: it stayed with the new names, the new line, the new title code and the old minimum
  width each taken out in turn. The old file gave none. Which removed binding had hidden it was not established.

## Watch out
- A running KWin keeps the old effect library mapped until the next login, so installing the fix does not stop the
  crash in the session that is already open.
- The hidden session has no X server by default. It needs a private socket folder with the sticky bit and the listening
  socket handed to KWin by the caller; the folder shared with the real session is refused inside the sandbox.

In the code: kwin/glass/kvarts-glass.cpp, watch() and forget(); MALLOC_PERTURB_ to scrub freed memory;
`--perms 1777 --tmpfs /tmp/.X11-unix` in a copy of scripts/kvarts-sandbox, `--xwayland-fd`/`--xwayland-display` for KWin.
Each screenshot with a live task manager on screen waits about 17 s for a still picture, and a held Alt that gives up
after a minute then closes the switcher before the last frame.

In the code: scripts/kvarts-dev starts KWin with 2>/dev/null; `journalctl --user -b | grep kvarts-<look name>`;
packages/switchers/kvarts/Main.qml, `row.picked` written in place().
