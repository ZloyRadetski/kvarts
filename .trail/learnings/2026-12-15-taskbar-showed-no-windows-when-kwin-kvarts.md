---
title: "Taskbar showed no windows when KWin reused a script id that was still taken: the bridge script loaded but never ran"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 27, tokens: 159862 }
id: l-b47b7040
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-wmd/src/main.rs
  - kwin/scripts/kvarts-wm/contents/code/main.js
  - crates/kvarts-authd/src/helper.rs
  - crates/kvarts-authd/src/main.rs
  - crates/kvarts-authd/src/users.rs
  - crates/kvarts-clipd/src/main.rs
  - crates/kvarts-config/src/input.rs
  - crates/kvarts-config/src/monitors.rs
  - crates/kvarts-config/src/store.rs
  - crates/kvarts-config/tests/apply.rs
---

## Decided
After the window bridge script was unloaded and loaded many times (installs, reload loops), the taskbar lost all windows and ignored clicks. kvarts-wmd's watchdog reloaded the script every ~48 s and each reload came back dead.
Workspace has ~944 unit tests (cargo test --workspace). They are hermetic: temp dirs, no D-Bus, no services. Renamed settings keys are now resolved as a chain, like the profile loader does.

## Tried and ruled out
- Waiting between unloadScript and loadScript (0.3 s, 1.2 s) and pausing between load and run: neither fixed it.
- A poll that outlives D-Bus's 25 s limit: real (a stale poll could hold the queue lock), so the whole wait is now capped at 20 s, but it was not the cause here.
- Screenshots to look at the result: spectacle -a captures the user's active window (a video call), never use it.
Unit tests cannot catch the window bridge going dead after a KWin script reload: that failure lives between the daemon and KWin.

## Watch out
- KWin gives a new script the id "number of scripts loaded", so a gap left by an unload makes the next script take an id whose D-Bus object /Scripting/ScriptN still exists. loadScript returns that id, run succeeds, and the script never executes (not even a print). The same file under any other name fails the same way.
- Diagnose: `qdbus6 org.kde.KWin | grep ^/Scripting/Script` shows a gap and the id loadScript returns is already listed. A probe script with print() shows nothing in the journal.
- Fix without restarting KWin: `qdbus6 org.kde.KWin /Scripting/ScriptN org.kde.kwin.Script.stop` on the stale object, then wmd's next reload works.
- install.sh replaces the script directory and restarts the services at once; do not run it repeatedly while testing.

In the code: crates/kvarts-wmd/src/main.rs (next_command timeout, load_script_inner), kwin/scripts/kvarts-wm/contents/code/main.js.
- After install, check the live state: window count on wm.sock above zero and no repeated "script vanished" in the wmd journal.
- A new key rename rule must keep working when chained with older rules.

In the code: crates/kvarts-config/src/store.rs (moved_key), crates/kvarts-config/tests/, crates/kvarts-wmd tests with paused tokio time.
