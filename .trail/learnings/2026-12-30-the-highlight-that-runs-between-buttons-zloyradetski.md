---
title: "The highlight that runs between buttons is drawn over them, and a broken QML piece made it vanish without a word"
author: ZloyRadetski
date: 2026-12-30
branch: architecture
cost: { minutes: 71, tokens: 598216 }
id: l-05a60db5
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-cutout/src/cut.rs
  - crates/kvarts-cutout/src/depth.rs
  - crates/kvarts-cutout/src/fetch.rs
  - crates/kvarts-cutout/src/main.rs
  - docs/WIDGETS.md
  - i18n/ru.po
  - i18n/template.pot
  - settings/20-appearance.toml
  - shell/kvarts/modules/Depth.qml
  - shell/kvarts/modules/DepthShift.qml
---

## Decided
The user asked for animated dropdown menus and for focus to flow from button to button in every Kvarts window. The highlight is a short-lived drop drawn above the buttons, because buttons paint their own opaque fill and would hide a plate under them. It crosses only a small gap; keyboard corners cross any distance. One setting switches it off, and "Less motion" does too.

## Tried and ruled out
- Calling the QML piece Flow: QtQuick already has a Flow.
- Naming properties `right` and `down` on the drop: Item already has a final `right`, the component then failed to load, createObject returned null and nothing reached the log, so the whole QML side looked "done" while nothing moved.

## Watch out
- Unit tests and a clean log do not show that a QML animation runs: take a picture mid-flight, with animations slowed several times.
- The hidden test session does not start the file manager; start that shell slot by hand, and restart the whole session after editing QML.
- Slint root components cannot read `parent`, and a component must be declared before its use.
- Worktrees that share the build folder can leave test binaries pointing at a removed tree: touch the crate and run again.

In the code: shell/qml/Kvarts/Controls/{Glide,GlideDrop}.qml, glide.js; crates/kvarts-ui/ui/kit.slint (Gliding, Flows, Hints, Runner, MenuSheet); `anim.flow` in settings/71-animations.toml; `KVARTS_SLOT=file-manager quickshell -p $LOOK_W/root/shell/kvarts` inside tests/look/shoot.sh; `component.errorString()` to see why createObject returns null.
