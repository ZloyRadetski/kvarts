---
title: Screen recording failed silently on newer ffmpeg and on odd-sized windows; check the user journal for the real cause
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 8, tokens: 87728 }
id: l-5ff6eaa5
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-wmd/src/portal.rs
  - packages/file-pickers/kvarts/FileGrid.qml
  - packages/file-pickers/kvarts/FileList.qml
  - packages/file-pickers/kvarts/Main.qml
  - shell/kvarts/modules/ScreenPickOverlay.qml
  - shell/qml/Kvarts/Controls/glyphs.js
  - shell/kvarts/modules/Widgets.qml
  - shell/qml/Kvarts/Controls/ContextMenu.qml
  - shell/qml/Kvarts/Controls/PopupMenu.qml
  - shell/qml/Kvarts/Controls/Fx.qml
---

## Decided
Recording errors only show up in the user journal (kvarts-wmd stderr), not in the UI. Read `journalctl --user` for kvarts-wmd first. Even sizes are forced in the GStreamer pipeline with a stepped caps range, so no size has to be known in advance.
Closing a menu is the opening animation run from progress 1 to 0. The per-item stagger helpers and the card height reveal use the same formulas both ways.
The card with thumbnails, name and target is one component, because a second copy for the external drag would drift from the first. Inside the window it follows the pointer; when the drag leaves the window the same card is grabbed to an image and given to the system drag. The external drag carrier is also one shared control, not a copy in each view.

## Tried and ruled out
Rounding sizes in Rust only works for region capture; window and output capture have unknown sizes, so that was not enough.
Separate close behaviour (items just fading, card not shrinking) was what existed before; the user wanted the same animation as opening.

## Watch out
- ffmpeg 9 treats thread_queue_size as a muxer option, so it is invalid before an input and aborts the whole recording when audio is on.
- x264enc refuses odd width or height (checked with videotestsrc 641x481).
- A window resized to an odd size mid-recording was not tested.
- Native external drag: Drag.startDrag needs Drag.active first, and the hand-off must happen only when the pointer is outside the window, or it kills the internal drag.

In the code: crates/kvarts-wmd/src/portal.rs (gst-launch args, ffmpeg args); packages/file-pickers/kvarts/FileGrid.qml and FileList.qml (extDrag).
- A package that reads `entering` and does something different on close breaks the rule (cascade did, now fixed). Make effects depend only on `p`.
- Not checked by eye with a real pointer.

In the code: shell/qml/Kvarts/Controls/Fx.qml (itemT, itemScale, itemOpacity, itemDy, revealFrac); packages/animations/cascade/Effect.qml.
- Not checked by eye with a real drag to another app; the compositor draws the drag icon, so transparency and offset may differ.
- The image grab is asynchronous, so a 150 ms timer starts the drag bare if the grab is late; otherwise a drag could hang on its picture.
- The card must be visible (drawn off to the side) because the grab fails on an invisible item.

In the code: shell/qml/Kvarts/Controls/DragCard.qml, ExternalDrag.qml; used in FileManagerWindow.qml, FileGrid.qml, FileList.qml.
