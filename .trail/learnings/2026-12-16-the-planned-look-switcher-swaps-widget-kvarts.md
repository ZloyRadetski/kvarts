---
title: "The planned look switcher swaps widget presets and whole profiles, not theme files"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 20, tokens: 154625 }
id: l-a776ea85
scope: repo
status: active
src: agent
touches:
  - docs/SWITCHER.md
  - shell/kvarts/shell.qml
  - crates/kvarts-settings/src/main.rs
  - i18n/ru.po
  - i18n/template.pot
  - scripts/kvarts-dev
  - settings/45-looks.toml
  - shell/kvarts/modules/WidgetDrawer.qml
  - crates/kvarts-shelld/src/main.rs
  - docs/ARCHITECTURE.md
---

## Decided
- A carousel window with two tabs: "desktop" means the widget editor's presets, "global" means the existing settings profiles. The user defined both; theme files are not a third thing to switch, a theme is part of a profile.
- Because a profile means "all settings", widget options, pinned apps and task order are planned to move into the profile.
- The window is hosted by the wallpaper process on demand, like the colour picker, to avoid paying memory for another process.
Every desktop part is its own process but all load the same entry file, so a type error in one new module makes them all fail to load. Run new QML in the nested session before installing and restarting on the real machine.
The nested dev session must tell its private D-Bus which display to use before anything starts. Without it, programs the bus launches itself (file chooser portals) inherit the host's display, so a test dialog appears on the user's screen and never shows in the screenshot.
The slot services restart "directly", skipping the failed state, so the failure handler runs only when systemd really gives up. By default every restart passes through "failed" and fires it each time.

## Tried and ruled out
- A theme tab with "apply cleanly": the user meant widget presets, not themes.
- Snapshot-style global presets: the user meant the profiles that Settings already has.
Installing straight away: the whole shell went down for half a minute because a new module missed an import.

## Watch out
- A third-party switcher package that hangs would hang the wallpaper process and reopen after restart, so the daemon has to close the popup and disable the package.
- A wallpapers tab was offered and not answered.

In the code: docs/SWITCHER.md (plan, no code yet).
In the code: shell/kvarts/shell.qml; `scripts/kvarts-dev virtual` with KVARTS_DEV_HOOK.
In the code: `scripts/kvarts-dev`, `dbus-update-activation-environment` right after WAYLAND_DISPLAY is set.
Seen only with a real kill in the test VM; the nested dev session has no systemd units.
In the code: `session/systemd/kvarts-slot@.service` RestartMode=direct, and OnFailure= there.
