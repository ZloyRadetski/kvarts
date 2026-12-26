---
title: The built-in Quickshell password agent loses a request when a second one arrives
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 1, tokens: 6041 }
id: l-801a993e
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-shelld/src/main.rs
---

## Decided
- The password window is its own slot and only draws; the platform object registers the agent in that slot's process alone, so no other package can take requests or read passwords. KDE's agent is no longer started.

## Tried and ruled out
- Trusting a transient unit's "success" as proof that the password was accepted: a unit that is still waiting also reports success. Read the journal instead. A correct password has not yet been seen to work.

## Watch out
- Quickshell 0.3.2 keeps the active request out of its queue, so a second request replaces the first, which is never answered until the agent restarts. Seen in the test VM and confirmed in its source; QML cannot work around it.
- Cancelled and failed requests both count towards the PAM lockout: three lock the account for ten minutes. Do not repeat password tests in a row.
- A menu that opens under a resting pointer gets a pointer event at once; choose a tile only when the pointer has moved, or Enter may shut the machine down.

In the code: shell/qml/Kvarts/Auth.qml, packages/polkit/kvarts/Main.qml, packages/session-menu/kvarts/Main.qml, crates/kvarts-shelld/src/main.rs. Upstream: src/services/polkit/agentimpl.cpp (initiateAuthentication).
