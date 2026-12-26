---
title: A closed window stayed on the taskbar because a late update overtook its removal
author: Kvarts
date: 2026-12-18
branch: architecture
id: l-471ed731
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-wmd/src/main.rs
---

## Decided
The window service remembers recently removed window ids and ignores updates for them. A Dolphin file-move progress window stayed in the list after its process had exited.
The bus library runs each incoming call in its own task, so the last title update of a closing window can be handled after its removal.
In the code: `State::gone` in crates/kvarts-wmd/src/main.rs.

## Tried and ruled out
- Turning task spawning off for the whole interface to keep call order: the long poll for the next command would block every other call.

## Watch out
- Call order from the window-list script to the service is not guaranteed.
- The cause is inferred from the dead window in the service list and the dispatch code; the race was not reproduced live, only by a unit test.
- A ghost entry is told apart from a real one by asking the window manager for that window id: an empty answer means it is gone.
