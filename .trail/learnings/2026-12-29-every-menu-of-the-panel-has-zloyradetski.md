---
title: "Every menu of the panel has one working picture made of grain, and grain is one shared part"
author: ZloyRadetski
date: 2026-12-29
branch: panel-menus
cost: { minutes: 75, tokens: 1424388 }
id: l-3b239166
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-config/src/source.rs
  - crates/kvarts-equalizer/Cargo.toml
  - crates/kvarts-equalizer/build.rs
  - crates/kvarts-equalizer/src/autoeq.rs
  - crates/kvarts-equalizer/src/dsp.rs
  - crates/kvarts-equalizer/src/engine.rs
  - crates/kvarts-equalizer/src/main.rs
  - crates/kvarts-equalizer/src/model.rs
  - crates/kvarts-equalizer/src/ui.rs
---

## Decided
The user approved the mock-ups of all the panel menus and asked for them in the system. Every menu opens with one picture that is the main thing itself (loudness, the networks around, the battery, the cover, the day), shows real data and can be dragged where it is a quantity. The picture does not scroll away. The full settings moved from a row at the bottom to a button in the head; the foot is for actions on everything, such as clearing.
The cover in the player is drawn in grain by default, and a setting gives the true picture back.
A menu takes the height of its contents when it opens and keeps it while it is up.
The menu with quick settings stays although the default panel has none: the Tone style uses it.

## Tried and ruled out
Four devices in a row in the Bluetooth menu cut every name to a few letters, so there are three.
The equalizer in the sound menu has no heading of its own: its switch says the same word.

## Watch out
The equalizer's presets are read by starting its program, so they are asked for when the pointer comes to the icon; otherwise the menu is measured without them and has to scroll.
The hidden test session has no screenshot program; ask the window manager for the picture directly.
In the code: `Grain`, `GrainSlider` and the others in `shell/qml/Kvarts/Controls`; `PanelPopup.fit`, `hero`, `foot`; `panel-parts.player.cover`; `packages/panel-parts/*/Popup.qml`; KWin's `org.kde.KWin.ScreenShot2.CaptureWorkspace` with `KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1`.
