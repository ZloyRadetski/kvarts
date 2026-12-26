---
title: "The interface follows Apple's guidelines: ask only where nothing can be taken back, and offer undo elsewhere"
author: Kvarts
date: 2026-12-26
branch: hig
cost: { minutes: 1, tokens: 0 }
id: l-2fa9b643
scope: repo
status: active
src: agent
touches:
  - docs/HIG.md
---

## Decided
The interface was brought in line with Apple's guidelines by one plan of about ninety items. The user's decisions: always ask before shutting down, restarting and logging out; Super + middle click keeps closing the window; the login screen lists people; window buttons grow both in hit area and in drawing. Destructive actions elsewhere are done at once and can be taken back for a while, instead of asking.
What several windows need from the system is answered by the shared module, not by each window: Caps Lock and the coordinates of time zones moved there after a test caught two windows starting programs.
## Tried and ruled out
Letting each package read the system itself: a test forbids it, and the greeter and the password window had already grown two ways to see Caps Lock.
## Watch out
Popups take no keyboard focus by design, so the panel has its own shortcut. The window manager daemon and Settings must be installed together: the screen trial of 15 seconds is led by the daemon.
A new string in a settings manifest fails two tests until the catalogue is updated, and the workspace test run stops at the first failing crate unless told not to.
In the code: docs/HIG.md, Keyboard.capsLock / Keyboard.look(), TimeZones.place() / .system, `cargo run -p kvarts-i18n -- update`, `cargo test --workspace --no-fail-fast`.
