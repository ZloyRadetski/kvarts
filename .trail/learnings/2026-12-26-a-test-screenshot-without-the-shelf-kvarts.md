---
title: A test screenshot without the shelf or notifications does not mean they failed to draw
author: Kvarts
date: 2026-12-26
branch: worktree-agent-a51741551a705904d
cost: { minutes: 28, tokens: 293750 }
id: l-c442abe3
scope: repo
status: active
src: agent
touches:
  - packages/session-menu/kvarts/Main.qml
  - docs/ARCHITECTURE.md
  - session/systemd/kvarts-recordd.service
  - settings/75-shortcuts.toml
  - settings/77-recording.toml
  - packages/launchers/kvarts/Main.qml
  - packages/launchers/kvarts/i18n/ru.po
  - packages/session-menu/kvarts/i18n/ru.po
  - packages/session-menu/kvarts/kvarts.toml
  - packages/clipboard/kvarts/Main.qml
---

## Decided
In a nested test session, check the shelf and notification popups with a temporary copy of the packages whose layer namespace is changed, then point the builtin folder at that copy. Their window type keeps them out of screen captures on purpose, so the screenshot comes out blank while the window is in fact visible.

## Tried and ruled out
Looking for a loading or visibility bug from the blank screenshot: the window reported visible with its item, and no warning was logged.

## Watch out
Never commit the changed namespace: it is what hides these windows from screen sharing.

In the code: `WlrLayershell.namespace: "utility"` in packages/shelves and packages/notifications; `scripts/kvarts-sandbox`; fake `systemctl`/`loginctl` first in PATH make the power actions testable.
