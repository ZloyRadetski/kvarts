---
title: "A closing window of the shell still looks like a layer window, but its layer surface is already destroyed: never ask it anything"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 28, tokens: 324730 }
id: l-6161f620
scope: repo
status: active
src: agent
touches:
  - kwin/glass/kvarts-glass.cpp
  - kwin/motion/kvarts-jelly.cpp
  - kwin/motion/jelly.h
  - kwin/stretch/contents/code/main.js
---

## Decided
The glass effect crashed KWin when the taskbar closed (seen as SIGABRT from a bad allocation, and as SIGSEGV): while
the window plays its closing animation KWin keeps a raw pointer to the destroyed layer surface, and working out the
name the glass tone is told under read it. A closing window now keeps the name it had. Check the window is not deleted
before reaching for its shell surface, in any effect.
The soft window's springs are stepped by one steady clock, every second counts (up to one per picture), and a window that takes a new size without being resized by hand (maximised, tiled, pulled off a tile) loses its bend at once. The user saw a window stay bent for a while after dragging it to the top edge while a game held most of the video memory.
To see why a window effect did or did not animate, print from the effect (a throwaway copy inside the hidden session) and read the user's journal. Screenshots alone could not tell an instant change from a finished glide.

In the code: run the hidden session of scripts/kvarts-dev with QT_LOGGING_RULES='js.debug=true', then `journalctl --user --since '-2 min' -o cat | grep <marker>`. The effect probed was kwin/stretch/contents/code/main.js.

## Tried and ruled out
- Reproducing it by opening and closing shell menus: their material never turns light or dark, so the tone code does
  not run for them. It takes a surface with a turning material (the taskbar under the liquid glass look).
Timing by each screen's presentation time, with at most a tenth of a second per picture: a picture whose time lies ahead stops the springs for the others, and slow pictures play the swing in slow motion. The hidden test session, with one screen and no load, never showed the bend, so which of the two it was on the user's machine is not proven.
Redirecting the hidden KWin's error output in scripts/kvarts-dev to a file: the file stays empty, because Qt logs to the journal when not on a terminal.

## Watch out
- A running KWin keeps the old effect library mapped until the next login.
- The reproduction is deterministic: in the hidden session use the liquid glass look, load the effect, set
  MALLOC_PERTURB_, kill the panel slot and call the effect's debug "plates" during the next quarter second.

In the code: kwin/glass/kvarts-glass.cpp, placeOf() and decide(); LayerShellV1Window::m_shellSurface.
The same journal had KWin failing to allocate graphics buffers for its own inner windows; that is memory pressure and not something our effects can fix. A screenshot taken then still shows the bend.
In the code: kwin/motion/kvarts-jelly.cpp prePaintWindow and changed(), Sheet::rest in kwin/motion/jelly.h.
