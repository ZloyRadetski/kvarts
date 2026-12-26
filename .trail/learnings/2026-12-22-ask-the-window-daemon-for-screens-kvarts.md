---
title: "Ask the window daemon for screens by the message type, or settings freeze"
author: Kvarts
date: 2026-12-22
branch: architecture
cost: { minutes: 1, tokens: 7115 }
id: l-dacb323f
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/source.rs
---

## Decided
The Recording page was slow because the screen list waited for a reply field the daemon never sends, so it read unrelated window events until a 2 s silence, then showed no monitors.
## Tried and ruled out
Audio device listing was suspected first; it takes about 20 ms.
## Watch out
Daemon events are tagged by `type`. Busy window titles keep the socket talking, so the wait grows with desktop activity.
In the code: `outputs_event` in crates/kvarts-config/src/source.rs; also used by input.rs `map_pass`.
