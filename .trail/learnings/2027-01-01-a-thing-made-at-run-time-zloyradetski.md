---
title: "A thing made at run time dies with whoever made it, so the running highlight is made by its own shared library"
author: ZloyRadetski
date: 2027-01-01
branch: architecture
cost: { minutes: 75, tokens: 694127 }
id: l-fed4cd3b
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/glide.js
  - CHANGELOG.md
  - CHANGELOG.ru.md
  - packages/file-pickers/kvarts/Strip.qml
  - shell/qml/Kvarts/Controls/Corners.qml
  - shell/qml/Kvarts/Controls/Glide.qml
  - shell/qml/Kvarts/Controls/GlideDrop.qml
  - shell/qml/Kvarts/Controls/SlidePlate.qml
  - shell/qml/Kvarts/Controls/Tip.qml
  - packages/file-pickers/kvarts/Main.qml
---

## Decided
The flying highlight and the hint under the pointer must never outlive, or be orphaned by, the button that asked for them. The highlight is now made by the shared script that remembers where it is, not by the button. Buttons and rows are rebuilt all the time (a list of places when free disk space changes, the task buttons, the path after going to a folder); a highlight made by one of them lost its code the moment that one was destroyed, and stayed on screen for good. The user saw many outlines lit at once.
When the user said the file manager resizes abruptly, the cause found was the layout: the right panel about the folder appears all at once, so a window made 20 px wider gets a list some 260 px narrower, and the sidebar steps to its wider size at another threshold. A fix (a later, sliding right panel and a sidebar that widens gradually) was proposed to the user and is not yet made or approved.
"The file manager resizes abruptly" means the window itself follows the mouse in jumps and feels heavy. The user rejected the explanation by panels that appear at certain widths, so the statement about that cause saved earlier on this day is wrong for this complaint and the proposed panel changes are not a fix for it. Judge it by how often the window gets a new size on the live desktop, next to another program on the same screen.
Rows of a file view are laid anew at every change of width, so nothing under them may be made or worked out again just because of that. A repeater over a number destroys and makes all its items when the number changes, and the number of tiles in a line changes while a window is dragged. The tiles and the pooled lines now take a model that only grows (the shared `Slots` of Kvarts.Controls), and a tile or a line takes over its file only when it is another file. This cut the worst hitches about in half; the typical time per size stayed the same.
A large pass to lower memory use and background work was reviewed, and these parts of it were taken back:
the shell processes keep the Qt platform theme; the effect that cuts corners always stays active; a pinned clipboard
picture is never dropped to keep a size limit; every write of a night light key tells running programs; the cover art keeps
its picture cache; a permission file is looked at on every call; the search index is still renewed after a minute; the
login screen renewal still runs at login; clocks follow the system clock instead of a slow timer.

## Tried and ruled out
The software renderer was the first suspect for "outlines that stay": it draws static views the same as the graphics card, and a file manager on the card takes about twice the memory, so the renderer was left alone.
Slow drawing on the processor: a frame during a change of width took about 2 ms, 7 ms at worst, so moving this window to the graphics card would not help.
Slow drawing as such, and the differences a test session can copy: with a real mouse drag, the same settings, a folder of the same names, the same service environment, window height and all the modules that share the process, a new frame was ready about 5 ms after a new size. On the live desktop the window got a new size only every 38 ms (62 ms at the 90th percentile), a terminal every 5 ms. The cause is not found yet. Resizing by a window manager script does not show it at all.
Restarting the process: no change, so it was not something piled up over time. The list view: does not reproduce it, about 5 ms per size, so a test has to use tiles, which is what the user's home folder shows. The panels that appear at certain widths, software drawing and KWin were not the cause.
- An empty platform theme for the shell processes, to save a second theme load: the shell lost its colours and dialogs.
- Letting the corner effect go inactive once it has prepared the first graphics card: on a second card corners are drawn wrongly.
- Limiting the size of a widget's photo in both directions: a panorama then takes about sixteen times more memory.
- Looking at a permission file at most four times a second: a taken-back permission keeps working for a moment.
- Renewing the search index every ten minutes: new files are not found for a long time.
- Picking the best search results without a tie rule: programs with the same score came out in a random order.

## Watch out
Animations keep running on such an orphan, so it looks alive, but its finished handler and bindings never run. A clean log and a still picture do not show it. To see it: slow the animations down in a test session (anim.scale = 20), move the pointer to the next sidebar row and click the group header before the highlight arrives.

In the code: shell/qml/Kvarts/Controls/glide.js (send), GlideDrop.qml, Tip.qml. The old symptom in the journal: "glide.js: TypeError: Property 'destroy' of object TypeError".
Measured on a folder of seven entries, with the size changed by a window manager script, not by the mouse; a large folder with thumbnails was not measured. The user's settings also turn a window to glass while it is resized, which may be what is meant by abrupt.

In the code: packages/file-pickers/kvarts/Main.qml (detailsFit: width > 1000, panel 284 px; sideWidth: 180 below 760), Strip.qml (roomy 620). Frame times: QSG_RENDER_TIMING=1 and QT_LOGGING_RULES="qt.scenegraph.time.renderloop.debug=true" in a hidden test session with KVARTS_DEV_SIZE=2560x1440.
A hidden session does not load the wobble effect by itself. With a Russian locale the window title is translated, so a test that finds the window by its English title picks nothing. The faked clock has to be off for timing.

In the code: tests/look/shoot.sh with KVARTS_LOOK_GLASS=1 KVARTS_DEV_SIZE=2560x1440, effect kvartsjelly loaded with loadEffect; start quickshell with LD_PRELOAD= and WAYLAND_DEBUG=client. Live count: a KWin script that notes the time of each frameGeometryChanged while window.resize is true. Service environment: kvarts-slot@aux (QT_QUICK_BACKEND=software, MALLOC_ARENA_MAX=1, MALLOC_TRIM_THRESHOLD_=65536).
On the live desktop the processor was pegged by the file manager's own main thread during a drag. What is left per size is spread over laying rows, bindings and software drawing; a further gain needs a cheaper relayout, not another repeater fix. Not yet confirmed by the user on the live desktop.

In the code: packages/file-pickers/kvarts/TileView.qml, FileScroll.qml, RowView.qml; shell/qml/Kvarts/Controls/Slots.qml. Hidden session, real mouse drag, 3 runs each: worst time from a new size to a frame 30-49 ms before, 13-26 ms after; worst gap between sizes 40-58 ms before, 25-37 ms after.
How much the kept changes save was never measured on a running desktop.
In the code: session/systemd/kvarts-slot@.service (QT_QPA_PLATFORMTHEME), kwin/corners/kvarts-corners.cpp (isActive),
crates/kvarts-ipc/src/grants.rs, crates/kvarts-searchd/src/main.rs, docs/PERF-PLAN.md.
