---
title: "A starting application is announced through the shell daemon, and its taskbar icon pulses until its window appears"
author: Kvarts
date: 2026-12-22
branch: architecture
cost: { minutes: 22, tokens: 258579 }
id: l-a8674a03
scope: repo
status: active
src: agent
touches:
  - packages/session-menu/kvarts/Main.qml
  - shell/qml/Kvarts/Controls/SlidePlate.qml
  - shell/qml/Kvarts/Controls/glyphs.js
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-shelld/src/main.rs
  - docs/ARCHITECTURE.md
  - i18n/ru.po
  - i18n/template.pot
  - packages/panels/README.md
  - packages/panels/kvarts/Main.qml
---

## Decided
The launcher, widgets and the panel are separate processes, so whoever starts a program tells the shell daemon and the daemon tells every slot. The panel gives an unpinned app its place at once. The user asked for a pulse; a bounce like in macOS and no movement are choices in Settings, Animations.

In the code: `ShellCommand::Launched` / `ShellEvent::Launched`, `Shell.announceLaunch`, `Windows.launching` / `isLaunching(app)`, `LaunchPulse.qml`, setting `anim.launch`.
- The bridge script is loaded under a name that is not the id of its installed package. On every reconfigure KWin unloads each installed script that kwinrc does not enable, and many Kvarts settings (keys, effects, frames, snapping, layouts) call reconfigure, so clicks did nothing until the watchdog came by.
- The watchdog checks the script right after a command instead of only by timer; commands older than 5 s are dropped so windows do not jump late.
- Every daemon that serves a socket reports to systemd through one shared place, because systemd restarts only a crash, not a hang or a state poisoned by a panic. It asks for the watchdog itself once it serves, so a slow start is not taken for a hang.

In the code: SCRIPT / script_fault in crates/kvarts-wmd/src/main.rs, crates/kvarts-ipc/src/alive.rs, session/systemd/*.service.

## Watch out
- The state ends on a new window, on the app coming to the front, or after 20 seconds: a program may show no window or fail. A window that does not say whose it is ends the launch only when exactly one app is starting.
- Only launches through Apps.launch / Apps.run are announced; a program started from a terminal does not pulse.
- Repeater.itemAt() does not notify: a binding on it must also read `count`, otherwise it can stay null. This hid the plate under the first session menu tile on the first open, leaving dark on dark.
- The end of a poll is no sign of life: a dead script's last poll also takes a command and returns. Only a new poll counts.
- A snapshot that also refreshes something must skip that when kvarts_ipc::alive::probing() is true.
- Check by hand: call reconfigure on org.kde.KWin /KWin, then isScriptLoaded "kvarts-wm-bridge" must still be true.

## Tried and ruled out
- Exiting on every panic: a failed job in the file or recording daemon would cut off other copies or a recording. Only a poisoned state or the end of an essential task exits.
- A hang of kvarts-wmd as the cause of the dead taskbar: nothing in the journal showed one.
- Enabling the script in kwinrc: KWin would then load a second copy by itself, and the two would take each other's commands.
