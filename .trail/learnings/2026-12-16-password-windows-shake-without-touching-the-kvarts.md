---
title: "Password windows shake without touching the card's transform, and are checked without typing on the real screen"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 2, tokens: 72038 }
id: l-a4e6d84b
scope: repo
status: active
src: agent
touches:
  - packages/greeter/kvarts/Main.qml
  - packages/polkit/kvarts/Main.qml
  - shell/qml/Kvarts/Controls/SecretDots.qml
  - shell/qml/Kvarts/Controls/Shake.qml
  - shell/qml/Kvarts/Controls/qmldir
  - Cargo.lock
  - crates/kvarts-keys/src/lib.rs
  - crates/kvarts-keys/src/names.rs
  - crates/kvarts-settings/Cargo.toml
  - crates/kvarts-settings/src/main.rs
---

## Decided
- The password card is shaken by moving its centre anchor offset: the popup animation helper owns the card's `transform`, so a Translate added there would be replaced.
- Hidden input is drawn as our own dots over a transparent text field, so each new dot can grow past its size. Visible prompts stay plain text.
- A refusal shakes on the change of the `failed` flag to true; it is cleared when the next answer is sent, so every wrong answer shakes again.

## Watch out
- The login screen can be driven offscreen by a temporary wrapper package that types into the field and calls submit("wrong"). The password window cannot: its layer window has no offscreen backend, so compile it under Wayland.
- The real login screen runs from a system copy and changes only after it is re-applied (asks for the password).
- The live password window was not looked at after this change.

In the code: shell/qml/Kvarts/Controls/{SecretDots,Shake,Fx}.qml, packages/polkit/kvarts/Main.qml, packages/greeter/kvarts/Main.qml. KVARTS_GREETER_PACKAGE=file://<wrapper> QT_QPA_PLATFORM=offscreen quickshell -p ~/.local/share/kvarts/greeter-host; `kvarts-greeter apply`.
