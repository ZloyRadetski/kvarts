---
title: "Super + middle click closes shell layers too, and the shell cannot veto it"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 53802 }
id: l-ec7861dd
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/PackageHost.qml
  - shell/kvarts/modules/Wallpaper.qml
---

## Decided
Nothing changed yet; the user is asked to choose between a small KWin C++ effect that closes only normal windows, or making notifications dismiss properly on close.

## Tried and ruled out
A KWin window rule closeable=false for wmclass quickshell: existing layer windows still reported closeable=true, so it does not look like a way to stop it. KWin scripts have no pointer-button API, so a script cannot take over or cancel the binding.

## Watch out
The binding is KWin's own CommandAll2=Close (written by scripts/kvarts-wmmouse); it hits every layer surface (dock, wallpaper, notifications), all of which show as class quickshell with an empty title. The shell only gets onClosed, so PackageHost.qml and Wallpaper.qml rebuild the window after 50 ms; that is why things flash and come back.
In the code: shell/kvarts/modules/PackageHost.qml, shell/kvarts/modules/Wallpaper.qml, scripts/kvarts-wmmouse.
