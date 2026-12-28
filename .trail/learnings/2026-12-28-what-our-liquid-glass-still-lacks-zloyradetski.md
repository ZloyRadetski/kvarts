---
title: "What our liquid glass still lacks next to Apple's once shadow, margin and turning light are done"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 7, tokens: 4426 }
id: l-6ee72f5f
scope: repo
status: active
replaces: l-702fb223
src: agent
touches:
  - kwin/glass/liquid.h
  - kwin/glass/kvarts-glass.cpp
---

## Decided
Nothing is decided by the user yet: they asked again for the list of differences before any code. Done since the first
list: the picture is taken wider, shadow, light from beside, thickness by size, forming through the lens, the taskbar
turning light or dark. Still missing: light from the point of a press that spreads, plates merging and a menu growing out
of its button, glass inside application windows (dense on purpose), a highlight that moves, continuous corners, tint that
follows the brightness under it, light or dark per plate and not per whole bar, a clear variant, content fading under a
header while scrolling, an increased contrast mode, glass app icons. Proposed first: the answer to a press, as the most
visible for the least work.

## Watch out
The comparison is from the transcript of Apple's WWDC25 session 219 and from reading our code, not from pictures side by
side. Apple's 2026 revision is known only second hand (a slider from clear to tinted, which we already have in kind).
Menus not turning light is not a gap: Apple does not turn large elements either.

In the code: `[part.wave]` is at strength 0 for this look (inherited), `Press` shrinks instead of swelling; `lit()` in
`kwin/glass/liquid.h` has a fixed direction; `read()` in `kwin/glass/kvarts-glass.cpp` averages all plates of a surface.
