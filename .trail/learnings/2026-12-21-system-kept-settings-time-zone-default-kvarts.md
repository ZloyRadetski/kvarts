---
title: "System-kept settings (time zone, default apps, terminal, autostart) are read from the system and never stored in profiles"
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 62, tokens: 1097952 }
id: l-0fc1bdd1
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-settings/Cargo.toml
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-taskmgr/Cargo.toml
  - crates/kvarts-taskmgr/src/main.rs
  - crates/kvarts-taskmgr/ui/app.slint
  - crates/kvarts-taskmgr/ui/common.slint
  - crates/kvarts-taskmgr/ui/menu.slint
---

## Decided
Settings fields marked `state` belong to the system, not to Kvarts: the value is read from the system each time the page opens, applied at once in a background thread, and never written into a profile or theme. A profile switch must not change the time zone or the browser, and another tool (xdg-mime, timedatectl, a GNOME app) changing them must show up in Settings.

All .desktop reading (applications, mime defaults, terminal, autostart) lives in one shared module in kvarts-config; Settings, search, the file manager and the task manager all use it, so XDG rules (user copy shadows system, Hidden, OnlyShowIn, mimeapps.list chain) are done once.

Merged settings pages keep their old names as `aliases`, so `kvarts-settings proxy` and packages with `extends = "osd"` still work.
- KWin 6.8 stopped advertising kde_output_device_v2 as globals: screens are announced only through the new global kde_output_device_registry_v2 (its `output` event creates the devices). wmd binds the registry (version 21..=26) and falls back to the old device globals on older KWin. The crate wayland-protocols-plasma 0.3.12 (latest) has no registry, so the protocol XML is vendored and bindings are generated with wayland-scanner.
- Settings pages are one centered column (max 920 px) in manifest order. Sections have no card: a caps heading with an underline, then rows with no side padding, label on the left and control on the right (control width 320 px). Hand-written views (displays, Wi-Fi, Bluetooth, About) use the same pieces: DRow for a row, GroupHead for a heading with optional buttons on its right.
The applet menus (volume, power, network, Bluetooth, notifications, player) are built from shared pieces in
Kvarts.Controls: MenuColumn, SectionLabel, LevelRow, SwitchRow, MenuRow, ExpandRow, Segmented, MenuNote, and for the
player CoverArt, MediaButtons, MediaProgress. MenuColumn makes rows come in one after another by animating each
row's opacity and a Translate it adds to the row's `transform`; a row that becomes visible later drops in.

## Ruled out
Storing these as ordinary profile keys with an `apply` command: profiles would overwrite system state on every switch, and changes made outside Kvarts would be lost.

## Watch out
System autostart entries are only switched off (a user copy with Hidden=true), never deleted. After an autostart edit, `systemctl --user daemon-reload` makes the xdg autostart generator see it.

In the code: crates/kvarts-config/src/state.rs, crates/kvarts-config/src/desktop.rs, crates/kvarts-settings/src/state.rs, Registry::resolve_page in schema.rs.
- Symptom of the KWin change: wm.sock answers {"type":"outputs","outputs":[]} with no error and the Displays page says no screens. A registry dump shows kde_output_device_registry_v2 but no kde_output_device_v2.
- The `column` key in settings manifests is now ignored by the page builder.
- Never run a daemon binary with --help to probe it: wmd has no flags, starts, and takes over wm.sock.
In the code: crates/kvarts-wmd/src/outputs.rs (connect_and_query), crates/kvarts-wmd/src/plasma_out.rs, crates/kvarts-wmd/protocols/*.xml, crates/kvarts-settings/ui/app.slint (DRow, GroupHead, SecColumn, SectionCard).
- Do not bind `opacity` of MenuColumn's direct children; wrap such an item.
- Inside a child object, a bare name resolves to the child's own property first: SlidePlate has its own `at`, so
  Segmented must write `root.at` when it hands SlidePlate the chosen item.
- Repeater.itemAt() does not notify: read `count` in the same binding, or it stays null.
- The launcher's keyboard selection was stolen by hover events that Qt sends when rows move under a resting
  pointer; only a pointer move of 2 px or more may select.

In the code: shell/qml/Kvarts/Controls/MenuColumn.qml, Segmented.qml, SlidePlate.qml,
packages/launchers/kvarts/Main.qml (pointerMoved).

## Tried and ruled out
- Two balanced columns of cards (masonry): a short section left alone in one column made pages look ragged, and card insets put controls on different edges on different pages. The user rejected it ("убери эти бесконечные карточки").
Column populate/add/move transitions (animating `y`): when a row changed size while a transition ran (a Repeater
filling, a note showing), the transition was cut off and rows stayed on top of each other. Seen in the volume,
power and notification menus.
