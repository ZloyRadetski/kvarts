---
title: "Window manager effects must send pointer positions counted from the corner of the screen, not of the whole desktop"
author: Kvarts
date: 2026-12-24
branch: architecture
cost: { minutes: 2, tokens: 57748 }
id: l-be44460d
scope: repo
status: active
src: agent
touches:
  - kwin/shake/kvarts-shake.cpp
  - kwin/mouse/kvarts-mouse.cpp
  - packages/shelves/README.md
---

## Decided
The shelf called by a shake came up away from the pointer, because the effect sent desktop-wide coordinates and the shelf counts from the corner of its own screen. The effect converts them, not the shelf: shelf packages are replaceable, and their documented contract already says the position is on the given screen. The mouse effect did it this way already.

In the code: `tell()` in `kwin/shake/kvarts-shake.cpp` subtracts `output->geometry().topLeft()`; the same is in `kwin/mouse/kvarts-mouse.cpp`. The contract is in `packages/shelves/README.md`.

## Watch out
- With one screen at the corner of the desktop the mistake cannot be seen. Test with a second screen, or one that is moved down.
- The fix was built, installed and committed, but not yet checked with a real shake.
- Unloading and loading the effect in a running KWin reported success, but it was not confirmed that the new binary is in use: `/proc/<pid>/maps` of KWin is not readable. If the old behaviour stays, log out and in before looking for another cause.
