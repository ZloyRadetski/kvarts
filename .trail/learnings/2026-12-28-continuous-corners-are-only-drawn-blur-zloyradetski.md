---
title: "Continuous corners are only drawn: blur regions and windows stay circular arcs"
author: ZloyRadetski
date: 2026-12-28
branch: glass/corners
id: l-cd138b5f
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/check.rs
  - crates/kvarts-config/src/theme.rs
  - crates/kvarts-config/tests/one_look.rs
  - crates/kvarts-configd/src/main.rs
  - docs/GLASS-PARITY.md
  - docs/RICE-GUIDE.md
  - docs/facet/liquid-glass.md
  - kwin/glass/kvarts-glass.cpp
  - kwin/glass/liquid.h
  - kwin/motion/drag-glass.h
---

## Decided
Corners whose curvature grows from the straight side are a theme switch, and only our own drawn shapes take them (glass, lens, fill and hairline). The curve never reaches outside the arc of the same radius, so blur regions and input stay arcs and the glass effect goes on measuring the radius from them.
Windows and their frames keep arcs: the glass under a dragged window has to have the window's own shape.

In the code: `cornered` in kwin/glass/liquid.h (same text in glass.frag, lens.frag, cut.frag), uniform `ramp`, key `shape.continuous`, checks in kwin/glass/test.sh.
Before reading a difference as a regression, shoot the same scenes from an untouched copy of the base commit with the same binaries and compare the two folders: the reference pictures can be older than the branch.

In the code: `git archive HEAD | tar -x -C <dir>`, `git -C <dir> init`, then tests/look/check.sh there; tests/look/compare.sh <base> <mine>.

## Watch out
`smooth` and `in` are reserved words in GLSL, which rules out the obvious names.
Kept hidden sessions of several agents fill $XDG_RUNTIME_DIR (~160-270 MB each, a small tmpfs). The run then stops before the session starts and part logs stay empty; `bash -x tests/look/shoot.sh` shows "no space left".
Agents working in several worktrees of one session share the scratch folder and the cargo target folder: give each its own subfolder for binaries and pictures.
