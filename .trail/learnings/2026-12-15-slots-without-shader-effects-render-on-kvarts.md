---
title: "Slots without shader effects render on the CPU, because each slot process with a GL context costs tens of MB"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 7, tokens: 75511 }
id: l-ccf6771e
scope: repo
status: active
src: agent
touches:
  - Cargo.toml
  - session/install.sh
  - "session/systemd/kvarts-slot@.service"
  - session/systemd/slot-software.conf
---

## Decided
Every UI slot is its own quickshell process, so a fixed per-process cost is paid 8 times. On the NVIDIA driver each GL/EGL context (plus Mesa/LLVM and QtWidgets) cost 20-100 MB per slot. Slots whose packages draw no ShaderEffect/MultiEffect/layer (osd, notifications, polkit, session-menu, clipboard) run with QT_QUICK_BACKEND=software; measured PSS fell from 75-161 MB to 52-64 MB each. Panel, launcher and wallpaper stay on GPU (they use effects). Release builds are stripped with thin LTO.

## Tried and ruled out
- panic = "abort" in the release profile: daemons may rely on a panicking helper thread not killing the process, so it was left on unwind.
- Merging slots into one process (KVARTS_SLOT="a,b" works in shell.qml): kvarts-shelld supervises one kvarts-slot@<id>.service per slot, and one crash would take down all merged slots. Not done.

## Watch out
A user package for one of the software slots that uses ShaderEffect/MultiEffect will not render those effects. Also, the drop-in is installed by session/install.sh, so a plain `systemctl --user daemon-reload` is not enough.

In the code: session/systemd/slot-software.conf, session/install.sh (loop over the five slots), session/systemd/kvarts-slot@.service (MALLOC_ARENA_MAX=2), Cargo.toml [profile.release].
