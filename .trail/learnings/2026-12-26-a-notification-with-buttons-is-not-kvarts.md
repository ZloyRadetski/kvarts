---
title: A notification with buttons is not reported closed while it waits in the history
author: Kvarts
date: 2026-12-26
branch: worktree-agent-a51741551a705904d
cost: { minutes: 89, tokens: 609118 }
id: l-cc346d41
scope: repo
status: active
src: agent
touches:
  - packages/session-menu/kvarts/Main.qml
  - crates/kvarts-ui/ui/kit.slint
  - docs/STYLE.md
  - docs/lithic/look.md
  - packages/lockscreen/kvarts/Main.qml
  - scripts/kvarts-wmdeco
  - shell/lockscreen/contents/lockscreen/LockScreen.qml
  - shell/qml/Kvarts/Theme.qml
  - docs/ARCHITECTURE.md
  - session/systemd/kvarts-recordd.service
---

## Decided
A notification with buttons that gave no time of its own stays open after its popup is gone, so the buttons in the history still answer. The "closed" signal goes out only when it leaves the history for good (after the undo time), is dismissed, withdrawn or used. One with its own timeout is closed when the popup goes, as before, and loses its buttons. Buttons also go when the sender leaves the bus or the daemon restarts.
Why: the notification specification makes the id invalid once "closed" is sent, so many programs ignore a later action; a program that named a timeout expects the signal at that time.
In the code: crates/kvarts-notifyd/src/main.rs, `keep` in `notify` and `Core::settle`; a history entry has actions only while its id is in `open`.
## Tried and ruled out
Sending "closed" at expiry and still accepting presses: breaks the specification. Deferring it for every notification: scripts waiting for a timed one would hang.
## Watch out
`notify-send -A` without `-t` now waits until the entry is dealt with.
