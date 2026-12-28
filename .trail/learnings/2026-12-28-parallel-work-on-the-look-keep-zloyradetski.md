---
title: "Parallel work on the look: keep your own binaries and run one hidden session when others are up"
author: ZloyRadetski
date: 2026-12-28
branch: glass/scroll-edge
id: l-06a592a6
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/style.rs
  - docs/GLASS-PARITY.md
  - docs/RICE-GUIDE.md
  - docs/facet/components.md
  - docs/facet/liquid-glass.md
  - packages/widgets/inbox/Main.qml
  - rices/kvarts/style.toml
  - rices/liquid-glass/style.toml
  - shell/qml/Kvarts/Controls/ContextMenu.qml
  - shell/qml/Kvarts/Controls/MenuPane.qml
---

## Watch out
- Several worktrees sharing one cargo target folder overwrite each other's binaries. Build, then copy them at once into a folder of your own; a config daemon from another branch does not know your new style key, and QML only says "Unable to assign [undefined]".
- Agents spawned by one session share its scratchpad: use a subfolder of your own, or another one replaces your files under you.
- The look check runs three hidden sessions at once. With other sessions up, the runtime tmpfs fills: every scene is reported missing and the part logs are empty. Remove your sessions, or shoot all scenes in one session and compare.
- The stored look reference may be older than the main branch. Before blaming a difference on your change, shoot the unchanged commit and compare with that.

In the code: tests/look/check.sh, tests/look/shoot.sh (KVARTS_BIN, KVARTS_ROOT, KVARTS_LOOK_NAME), tests/look/compare.sh, CARGO_TARGET_DIR, $XDG_RUNTIME_DIR/kvarts-look*.
