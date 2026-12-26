---
title: "Logging out must stop the whole desktop, because the user's systemd outlives the login session"
author: Kvarts
date: 2026-12-23
branch: architecture
cost: { minutes: 38, tokens: 490796 }
id: l-85aa4f8b
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
  - crates/kvarts-wmd/src/main.rs
  - crates/kvarts-wmd/src/brightness.rs
---

## Decided
Log out stops the graphical session and the compositor through the user's systemd; the login session then ends by itself. The session script also clears leftovers of an earlier session at every start, because a crash or a forced end can leave them too.

In the code: `kvarts-sessiond` Logout, `finish` and the check at the top of `session/kvarts-session`.
The bar's position and size animations stay off until its window has drawn a frame at its real size, and the login slide starts only then. The window service loads the window-list script without pauses when there was no old copy to unload, and ignores the window manager's own start event if the script already went to that same instance.
Why: a layer window gets its size after it is created, so the bar glided from a wrong place through the visible area to its hidden one. The start event waited unread in the queue and caused a second load about 4 seconds later.
- Brightness answers are kept on disk. The same boot and the same screens mean no question at all; otherwise the remembered values are shown and the monitors are asked 25 seconds after the start. In a hidden test session the panel's first frame came after 1.35 s with the DDC question and after 0.27 s without it (three runs each).
- The panel is told where the windows of the last session will come up, so it arrives in its final shape instead of stretching under each window.
- The panel slides in only after the picture over the starting desktop has faded.

## Tried and ruled out
Ending only the login session (`loginctl terminate-session`): it killed the session script, and the compositor stayed alive without a screen for about ten seconds. A login in that time found everything "already started", started nothing, and froze on the wallpaper.
- Blaming the settings commands applied at login: they finish before the curtain lifts.
- Blaming the second script load for the blink: it resends the same windows, and the icons do not change.
- One graphics context for all windows of a process (basic render loop): starts about three times faster, but animations may lose the monitor's own refresh rate; not tried on the real desktop.
- Keeping Mesa's EGL out of the panel process on NVIDIA, also with threaded optimisation off: no gain (0.30 to 0.33 s in every variant), so no graphics variables were added; they would also leak into the programs started from the panel.
- The basic Qt render loop: starts faster, but may cap animations at 60 fps.

## Watch out
A logout with a login within seconds behaves differently from a reboot, so both need testing. A session that is really still open must not be closed by a second login. `/usr/local/bin/kvarts-session` is a root-owned copy, so an install without the password leaves the old one in place.
- The blink is a race: it showed in 3 of 6 runs, and only with the "ready" signal held back. Film several runs before calling it fixed.
- Creating graphics contexts takes most of a slot's start time on NVIDIA and holds its main thread, so signals that arrive meanwhile are handled late.
- A test session on a normal private bus starts the installed daemons by D-Bus activation, against the real settings. Use a bus config without service folders and separate config and state folders.

In the code: packages/panels/kvarts/Main.qml (drawn, glide, startupHidden), crates/kvarts-wmd/src/main.rs (load_script_inner `replaced`, `served`).
- A remembered bus number may belong to another monitor after a reboot, so the first brightness write asks first.
- A test session must have a fake ddcutil first in PATH, or it asks the real monitors and measures that.

In the code: `crates/kvarts-wmd/src/brightness.rs` (QUIET, Ddc), `reopen.rs` (expected), `Event::Expected`, `Windows.expected`, `overlap` in `packages/panels/kvarts/Main.qml`.
