---
title: The paper plane wallpaper change folds on the processor and only looks up pieces in its own small shader
author: ZloyRadetski
date: 2026-12-30
branch: architecture
cost: { minutes: 8, tokens: 132048 }
id: l-e3deb4e2
scope: repo
status: active
src: agent
touches:
  - i18n/ru.po
  - i18n/template.pot
  - settings/20-appearance.toml
  - shell/kvarts/modules/Wallpaper.qml
  - shell/qml/Kvarts/Controls/PaperPlane.qml
  - shell/qml/Kvarts/Controls/paperplane.frag
  - shell/qml/Kvarts/Controls/paperplane.frag.qsb
  - shell/qml/Kvarts/Controls/qmldir
  - tests/look/shot.py
---

## Decided
The folding is computed once per frame outside the shader, and the shader gets one matrix per piece of paper. Every crease runs through the nose, so half of the sheet is a row of sectors joined by hinges; eight pieces are enough at any moment, because the layers left out later lie hidden between others.
It has its own shader file instead of joining the big one with the other effects: that one already takes the driver about half a second the first time, and it is also used at login.
The effect keeps to the common duration setting. The user was told that 2500-3000 ms suits it better; the slider was not changed for them.

## Tried and ruled out
- Mirroring the flight along the long axis on an upright screen: the plane flew down. There only the sideways lean is mirrored.
- Soft shadow edges measured from the creases alone: a narrow piece throws a long spike in front of the nose, so the distance to the nose limits it too.

## Watch out
- Folds stop a few degrees short of flat on purpose, or layers in one plane flicker through each other.
- Judge it with bright, colourful pictures: on the dark built-in wallpapers most of the sheet and the shadow cannot be seen.
- Not checked: smoothness on the real monitors, and the look at the user's own duration.

In the code: shell/qml/Kvarts/Controls/PaperPlane.qml (fold), paperplane.frag (rebuild the .qsb with the command in its header; EYE must equal `eye` in the QML), Wallpaper.qml (`effects`, the Loader), settings/20-appearance.toml (three lists). Whole-shell check: scripts/kvarts-dev virtual with KVARTS_DEV_HOOK that swaps config.toml in KVARTS_CONFIG_DIR/profiles/default, anim.wallpaper_ms = 4000, tests/look/shot.py in a loop.
