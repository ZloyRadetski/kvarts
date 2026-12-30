---
title: "A running highlight in Slint starts its next way from where it is drawn, on its own clock"
author: ZloyRadetski
date: 2026-12-30
branch: architecture
cost: { minutes: 16, tokens: 110014 }
id: l-9c47cf54
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-ui/ui/kit.slint
---

## Decided
The user said the highlight that flows between buttons was crooked in the Slint windows. It now keeps a clock and its drawn place in the shared global, so a new target on the way continues from there, as in QML. Controls identify themselves by a number, not by their position.
## Tried and ruled out
- Flipping an animated value between 0 and 1 for each way: interrupted, it starts the next way from the middle while the start place is already the next button, so the light jumps.
- Recognising a control by its coordinates: after a scroll it no longer matches, and leaving is missed.
## Watch out
- The clock may be read only while the light is on its way, or the window redraws without end.
- A Slint timer already running is not started again by setting running to true: use restart().
- Slint has no ease-out-cubic, and its ease-out is softer than OutCubic of QML.
In the code: Gliding, Flows, Hints, Press in crates/kvarts-ui/ui/kit.slint; to see it: KVARTS_LOOK_HOOK with SLINT_SLOW_ANIMATIONS=10 and two pointer.py moves in a row.
