---
title: "Both cutout models are offered, and nothing of the neural net ships with Kvarts"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 17, tokens: 280937 }
id: l-b90d56b1
scope: repo
status: active
replaces: l-74827e0b
src: agent
touches:
  - crates/kvarts-config/src/packages.rs
  - shell/kvarts/modules/PackageHost.qml
---

## Decided
The user chose to offer both models, downloaded from the widget editor together with ONNX Runtime; no weights or runtime are bundled. The cutout runs in its own short-lived program, `cut` in `crates/kvarts-cutout/src/cut.rs`, so the shell never holds the net in memory.
Keep Super + middle click as "close" for application windows, and make every shell surface come back right after the window manager closes it.

## Tried and ruled out
BiRefNet-lite has the cleanest masks but takes about 6 GB even with the arena and memory pattern off; isnet-general-use is under 2 GB but finds nothing in some scenes (Dusk Peak). isnet-anime was mostly useless.
- KWin has no setting to exempt the shell's layer surfaces from its "all windows" mouse actions, and they report closeable=true, the desktop-type one included.
- Removing the close binding would take a wanted feature away.
- A KWin C++ input plugin would need root and a rebuild on every KWin update.

## Watch out
The program is a child of the desktop slot: without OOMPolicy=continue in the unit an out-of-memory kill would stop the desktop. A semicolon after an object block on one QML line stops the whole shell from loading. The hidden session finds packages through `roots` in `crates/kvarts-config/src/packages.rs`: point XDG_DATA_HOME at the repo, and seed config.toml.
In the code: `crates/kvarts-cutout/src/fetch.rs`, `shell/kvarts/modules/Depth.qml`, `session/systemd/kvarts-slot@.service`
A closed surface does not return by itself and the process stays alive, so systemd does not notice. Any new window the shell creates outside the package host needs its own handler. The desktop window is re-shown (widget state survives); packages are rebuilt, because toggling visibility from outside would break their bindings.
Quickshell logs piped through sed in the nested dev session are buffered and get lost on kill: run the instance under test separately, logging straight to a file.
In the code: shell/kvarts/modules/PackageHost.qml and Wallpaper.qml (onClosed); scripts/kvarts-wmmouse writes the binding. To reproduce, load a KWin script that calls closeWindow() on quickshell windows.
