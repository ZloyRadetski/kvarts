---
title: "What our liquid glass lacks next to Apple's, and why the picture behind it must be taken wider first"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 55, tokens: 660037 }
id: l-702fb223
scope: repo
status: active
src: agent
touches:
  - docs/CUSTOMIZING.md
  - docs/GLASS.md
  - i18n/ru.po
  - i18n/template.pot
  - kwin/motion/drag-glass.h
  - kwin/motion/kvarts-jelly.cpp
  - scripts/kvarts-kwinfx
  - settings/71-animations.toml
  - kwin/glass/kvarts-glass.cpp
  - kwin/glass/liquid.h
---

## Decided
Nothing is decided by the user yet: they asked for a list of differences before any code. The order proposed to them: take the picture behind a plate with a margin, then a shadow, then appearing through the lens instead of fading, then thickness by size, then switching between light and dark by what is behind.
The margin comes first because the glass now sees only what lies exactly under the plate: colour of bright things beside it cannot spill onto it, and the blur is cut off at the edge. A shadow coloured by the content needs the same margin.
Other gaps: no glow from the point of a press, plates do not merge, the highlight has a fixed direction, a tint is a flat mix, windows are dense on purpose.

In the code: `capture = plate.roundedOut()` in `kwin/glass/kvarts-glass.cpp`; `lit()` and `bent()` in `kwin/glass/liquid.h`; `dim`, `edge`, `refraction` in `rices/liquid-glass/style.toml`.
The glass of the taskbar turns light over something bright, and the icons and text on it turn dark; menus never turn. Turning the whole theme was not an option: menus and windows of the same process would have turned too, so each bar has a tone of its own. Light glass is the dark formula in the negative, which keeps the promised contrast. A panel says in its manifest that it repaints itself; without that its glass stays dark, because dark glass with unturned text is readable and light glass is not.
The shared watcher of files now waits for a single file that is missing, as it already did for folders, and its watches are set before it returns. The window service then reads the wish for glass after the watch, not before.

## Watch out
Switching between light and dark cannot be done in the shader alone: text and icons are drawn by the shell, which does not know how bright the picture behind a plate is. KWin would have to tell it.
The comparison is from Apple's WWDC25 session 219 and from reading our code, not from pictures side by side. Continuous corners and the layers of Apple's edge are from general knowledge, not from that session.
A wider picture also means more to blur and more repaints from things beside the plate; the cost is not measured.
With OpenGL ES on NVIDIA a texture asked for with floats comes out with bytes; reading floats from it fails without a word and gives zeros. Ask for the real type first.
The hidden test sessions keep about 270 MB each in the runtime folder of the user. A dozen of them fill it, and then the check of the look reports that every picture is missing. Remove your own after use.
In the code: `flip` in style.toml, `turns_light` in kvarts.toml, `GlassTone`, `Glass.ink`, `glass-light`.
The runtime folder is empty after a reboot, but not after a restart of a service or an install, so such a fault shows only at the first login. The panel then draws its dense stand-in and looks nearly black, and no log says why. Ask KWin whether the effect is loaded first.
In the code: `fswatch::Paths.files`, `glass.json`, `isEffectLoaded kvartsglass`.

## Tried and ruled out
Allowing it by the id of the standard taskbar: the Liquid Glass rice brings a panel with an id of its own, so exactly the look this was made for never turned.
A helper property inside the small border object of the shared surface: every surface that sets its border as a group then came out wrong, and the wallpaper went black with no message in any log.
Looking for the cause in the effect itself: it was built for the right KWin and supported. Nobody had asked KWin to load it.
