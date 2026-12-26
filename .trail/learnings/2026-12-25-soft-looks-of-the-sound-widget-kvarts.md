---
title: "Soft looks of the sound widget blur the bands before the shader, and the clipboard widget shows only pinned items"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 14, tokens: 275866 }
id: l-a8ad245d
scope: repo
status: active
src: agent
touches:
  - packages/widgets/soundbar/Main.qml
---

## Decided
The ribbon, helix and orb looks get the 64 bands blurred in QML once per frame, so that one loud band does not tear the shape. The clipboard widget lists only pinned items: the rest of the history may hold passwords and a desktop is seen by others.

## Tried and ruled out
Drawing the soft looks from the raw bands: with a smooth made-up spectrum they looked right, with real music they were jagged.
Blurring in the shader: it would read every band several times per pixel, while the blur in QML is 64 sums per frame.

## Watch out
Judge a new look with real sound, not with a made-up spectrum. What is written inside a MenuRow lands in its 20 px icon place; anything for the right end needs `parent: row`.
In the code: packages/widgets/soundbar/Main.qml (flowing, push), forms.frag; KVARTS_SANDBOX_AUDIO=1 lets a hidden test session hear the system.
