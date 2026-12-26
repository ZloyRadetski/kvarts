---
title: "Alt+Tab is our own row of live thumbnails drawn inside the window manager, and it ships with the repo"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 162, tokens: 1690758 }
id: l-b6a270b1
scope: repo
status: active
replaces: l-574b911c
src: agent
touches:
  - crates/kvarts-configd/src/main.rs
  - docs/lithic/components.md
  - i18n/ru.po
  - i18n/template.pot
  - kwin/kit/Config.qml
  - packages/switchers/kvarts/Main.qml
  - packages/switchers/kvarts/i18n/ru.po
  - packages/switchers/kvarts/i18n/template.pot
  - packages/switchers/kvarts/kvarts.toml
  - packaging/arch/PKGBUILD
---

## Decided
The switcher is a KWin tabbox package kept in the repo and staged into the user's folder under a name that carries a checksum, because KWin caches QML by path: an update under the same name shows the old picture until KWin restarts.
QML inside KWin cannot reach the shell's modules, so colours, fonts, corners and words come from a small INI file the config service writes; the picture re-reads it when it opens.
One row that shrinks and scrolls; no second or third row: the eye follows one line, and the glide between neighbours stays short.
The selection frame on the empty desktop is drawn in a layer of its own above the widgets, the mouse area stays below them.
Pause does not stop the pipeline: pictures and sound are dropped and later timestamps move back by the length of the gap, so one file comes out without a restart of the encoder or a second question about the screen.
The pill with the time and the corners of a region use a window name nobody else has, "splash", and the window manager script always hides it from captures. The privacy setting for notifications does not touch it.
The corners are four tiny windows, not one over the region: that would be composed with every recorded frame.
A drag moves a copy in a second window over the screen; the real one stays still, so the pointer has a fixed reference.
KWin puts an active full-screen window above everything, and it becomes active the moment the window over it is minimised, so the animation ran unseen behind it. The effect lifts the window for the time of the animation, and only then: lifting always would draw it over the taskbar it should go behind.
The user asked for the X-ray stack to have parallax and move from the pointer. The turn is part of the function that places a sheet, so frames, widgets, names and the drop target cannot drift apart. It works in the X-ray even when the desktop parallax is off, and stands still with animations off. It freezes while a widget is carried, or the target layer would slide away from the hand.
The user wants the X-ray to turn a little like a 3D object. The sheets stand at different depths of one scene that is turned about its middle, to the side and up or down, so near sheets are larger and everything follows from the angle.
The user asked for a third, better model and chose BiRefNet-V2. Of its variants the one for salient objects (HRSOD) was added as "Precise": whole objects, the cleanest edges, and no stray logos. The weights are half precision, about 5 GB at the peak and 16-18 s per picture on the CPU.
In the code: `MODELS` in `crates/kvarts-cutout/src/main.rs`, id `precise`; the address names a fixed commit of the author's repository, so the checksum cannot go stale.

## Watch out
Any overlay on the wallpaper must have z above 11 (the subject picture).

In the code:
- packages/switchers/kvarts/Main.qml, kwin/kit/Config.qml, scripts/kvarts-switcher, scripts/kvarts-kwin-kit
- $XDG_RUNTIME_DIR/kvarts/kwin-look.ini, written by kvarts-configd
- shell/kvarts/modules/DesktopSelection.qml, shell/kvarts/modules/Wallpaper.qml
The file may be opened only when every track's format is known. Packets before that must be kept, or a recording with sound loses its first two seconds (it did until 2026-12-25).
Screenshots do not show the pill either. To look at it in a test session, load a KWin script that sets excludeFromCapture to false for windows with `splash`.
A test session has no sound server: start pipewire with its own PIPEWIRE_CORE inside it and set PIPEWIRE_REMOTE for the whole session.

- crates/kvarts-record-engine/src/cuts.rs, main.rs (early), pipeline.rs (idle, mute)
- shell/kvarts/modules/RecordPill.qml, shell/qml/Kvarts/Controls/EdgeFloat.qml
- kwin/scripts/kvarts-wm/contents/code/main.js (isRecordMark)
A merely maximised window never had the problem. The lift is taken away when the screen locks, or the window could show over the lock screen. KWin's own squash animation is not covered.
In the code: kwin/motion/kvarts-lamp.cpp (lift, dropAll)
Straight boxes are drawn without smoothing by default; on a turned sheet that gives stairs, which crawl once it moves. The strength is limited by the frame: at full turn the stack already reaches almost to its right edge. Smoothness was judged from still pictures only.
In the code: shell/kvarts/modules/widgetGrid.js (sheet), Widgets.qml (swayX, swayY, sway), Cut.qml (antialiasing)
Keep it small, "a little" was the request; a tilt up or down of 0.17 rad sent the front sheet almost to the frame, 0.1 is used.
In the code: shell/kvarts/modules/widgetGrid.js (sheet, onSheet, sheetRows)
The precise model keeps only the main subject: on the Supra picture the girl without the car, on Dusk Peak it loses the foot of the mountain. It does not replace the quality model. The GPU was not measured; the runtime we download is for the CPU.

## Tried and ruled out
Pausing the GStreamer pipeline: the screen source and the live sound clocks drift apart and the muxer sees a hole.
Lifting a window that comes back too: one restored without being activated slid out over the full-screen window and then vanished behind it. An activated one is on top by itself.
Reusing the desktop parallax offsets: they move the content inside each sheet, and without the parallax zoom the edges of the picture would show.
Shifting each sheet by its depth and changing its own turn a little (the first version): the user said it was not the parallax they meant. The layers only slid, and the turn went against the slide, so no depth was read.
Judged by eye on six wallpapers (the user's Supra picture and five of ours).
- BiRefNet-V2 trained on DIS5K, half precision and int8: sharp edges, but it tears holes into the smooth body of the car.
- BiRefNet-V2 lite: loses most of the car.
- BiRefNet full (first version): a little cleaner than lite, 8 GB.
- BiRefNet HR-matting at 2048: 12 GB, 40-45 s, and half-transparent cars and mountains.
- ToonOut (anime) and Lucida: kept much of the background of the Supra picture.
