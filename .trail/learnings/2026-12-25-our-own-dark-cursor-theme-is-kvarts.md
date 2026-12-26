---
title: "Our own dark cursor theme is the default of Kvarts, and a default reaches a new user only through the global theme"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 2, tokens: 20046 }
id: l-db88f13e
scope: repo
status: active
replaces: l-b106c943
src: agent
touches:
  - cursors/build.py
  - themes/default.toml
  - settings/68-cursors.toml
  - session/install.sh
---

## Decided
- The user wants our cursor to be the default for everyone, not only on their machine.
- The look was chosen step by step on a preview: dark fill with a light edge; a short, well rounded kite arrow without a tail; compact macOS-like hands with three lines on the palm; the rainbow ball for waiting and also for working in the background.
- The built theme is committed next to its generator, so installing needs no drawing tools. Bitmaps are for every program, vector files for the window manager.

In the code: `cursors/build.py` draws into `cursors/kvarts`; run it after any change (needs rsvg-convert and Pillow). Size 24 is drawn on a 32 px canvas, as in Breeze.

## Tried and ruled out
- An elongated arrow, sharp corners, hands with long straight fingers, a blue ball for background work: the user turned each down.

## Watch out
- At login only values stored by the user or set by a global theme are applied; the default of a settings field alone never reaches the system. So the cursor is named in the global theme as well as in the field.
- Both ways of installing must ship the theme: the install script and the Arch package.
- A user who already chose a cursor keeps it.
- The Arch package was not built after the change, and the login screen was not looked at.

In the code: `themes/default.toml` [settings.look], `settings/68-cursors.toml`, the fallback in `scripts/kvarts-look`, `session/install.sh`, `packaging/arch/PKGBUILD`.
