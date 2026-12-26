---
title: "Which shell windows Super + middle click may dismiss is decided in the slot list, never by a package"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 4, tokens: 25934 }
id: l-8ade735a
scope: repo
status: active
replaces: l-ec7861dd
src: agent
touches:
  - crates/kvarts-config/src/slots.rs
  - shell/kvarts/modules/PackageHost.qml
  - shell/kvarts/shell.qml
  - slots.toml
---

## Decided
KWin's close binding reaches every layer window and the shell cannot veto it, so each slot says what closing means: closable = true (notifications, osd, launcher, session menu) clears its content or closes the popup, then the window is rebuilt; default false (panel, wallpaper, polkit) just rebuilds it. The flag lives in the trusted slot list only, because a package that could mark itself unclosable could make an overlay (a fake password prompt) that cannot be dismissed. Closes are rate-limited to one per 300 ms so a held button cannot loop.

## Tried and ruled out
A KWin window rule closeable=false for class quickshell did not change closeable on existing layer windows. KWin scripts have no pointer-button API. A C++ KWin effect that really blocks the close is the only way to stop the flicker of panel and wallpaper; left for later, it could read the same flag.

## Watch out
Closing the polkit dialog is not yet treated as a cancel of the request.
In the code: slots.toml (closable), shell/kvarts/modules/PackageHost.qml (onClosed), shell/kvarts/shell.qml, crates/kvarts-config/src/slots.rs.
