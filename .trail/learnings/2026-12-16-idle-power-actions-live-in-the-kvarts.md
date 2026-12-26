---
title: "Idle power actions live in the session service, and the KDE lock screen needs plasma-workspace"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 1, tokens: 4175 }
id: l-1b0d1d5c
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-sessiond/src/idle.rs
  - crates/kvarts-sessiond/src/awake.rs
  - settings/74-power.toml
---

## Decided
- The session service turns the screen off and suspends; KWin's own screen locker does the idle lock (we only write its settings), so a crash of ours cannot unlock and app inhibitors keep working.
- Keeping awake is its own permission, smaller than the right to shut down, and is released with the connection.
## Tried and ruled out
- Testing the lock in the clean VM: the KDE password greeter aborts without plasma-workspace (no look-and-feel), leaving a black locked screen. Not caused by Kvarts changes.
## Watch out
- With no lock settings file KDE locks after 5 minutes (measured in the VM: not at 270 s, locked at 330 s).
- A lock left in the VM is released with loginctl unlock-sessions.
In the code: `crates/kvarts-sessiond/src/idle.rs`, `crates/kvarts-sessiond/src/awake.rs`, `scripts/kvarts-lockopt`, `settings/74-power.toml`, permission `idle.inhibit`.
