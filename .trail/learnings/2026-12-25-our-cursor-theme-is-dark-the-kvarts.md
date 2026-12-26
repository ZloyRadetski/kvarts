---
title: "Our cursor theme is dark, the arrow has no tail, both waiting balls are rainbow, and the built files are committed"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 12, tokens: 143062 }
id: l-b106c943
scope: repo
status: active
src: agent
touches:
  - cursors/build.py
  - cursors/kvarts/cursors/00000000000000020006000e7e9ffc3f
  - cursors/kvarts/cursors/00008160000006810000408080010102
  - cursors/kvarts/cursors/03b6e0fcb3499374a867c041f52298f0
  - cursors/kvarts/cursors/08e8e1c95fe2fc01f976f1e063a24ccd
  - cursors/kvarts/cursors/1081e37283d90000800003c07f3ef6bf
  - cursors/kvarts/cursors/3085a0e285430894940527032f8b26df
  - cursors/kvarts/cursors/3ecb610c1bf2410f44200f48c40d3599
  - cursors/kvarts/cursors/4498f0e0c1937ffe01fd06f973665830
  - cursors/kvarts/cursors/5c6cd98b3f3ebcb1f9c7f1c204630408
---

## Decided
- The user chose the look step by step on a preview: dark fill with a light edge; a short, well rounded kite arrow without a tail; compact macOS-like hands with three lines on the palm; the rainbow ball for waiting and also for working in the background.
- The built theme is committed next to its generator, so installing needs no drawing tools.
- Two versions are shipped: bitmaps for every program, and vector ones for the window manager, sharp at any scale.
- The default for new installs is still Breeze; the user was asked about it and has not answered yet.

In the code: `cursors/build.py` draws into `cursors/kvarts`; run it after any change (needs rsvg-convert and Pillow). Size 24 is drawn on a 32 px canvas, as in Breeze.

## Tried and ruled out
- An elongated arrow: the user wanted it proportional. Sharp corners: they asked for more rounding.
- Hands with long straight fingers: they asked for a more natural hand, then one closer to macOS.
- A blue ball for working in the background: replaced by the rainbow one at the user's request.

## Watch out
- Setting `look.cursor` through the config daemon also runs its apply command; writing the config files by hand is not needed.
- The look on the live screen was not checked by Claude: the screenshot helper has no option for the pointer. Programs already open may keep the old cursor until restarted.
