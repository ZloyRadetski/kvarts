---
title: Taskbar seemed stuck at the bottom because the VM ran old daemons with new QML
author: Kvarts
date: 2026-12-10
branch: architecture
cost: { minutes: 40, tokens: 331909 }
id: l-b2d1099d
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/store.rs
  - Cargo.lock
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-i18n/src/main.rs
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-sessiond/Cargo.toml
  - crates/kvarts-sessiond/src/main.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-wmd/Cargo.toml
---

## Tried and ruled out
- The panel QML is fine: with current binaries `panels.kvarts.position` moves the Kvarts dock to top/left/right both through config.sock and through Settings (after pressing Save).

## Decided
- The cause was a stale VM deploy: QML and settings manifests had moved dock keys to `panels.kvarts.*` (per-package settings.toml, old `dock.*` migrated by MOVED in the config store), but the VM still ran configd/settings binaries built before that move, so the new key was never published.
- Deploy the whole tree (code + every binary + user units) in one step, never QML alone.
- The user wants a hard boundary: packages (panels, launcher, notifications…) and shared controls reach KWin, D-Bus and the system only through `import Kvarts`. Only Rust daemons know KWin/KDE/systemd, so another compositor later = another backend speaking the same proto.
- Keyboard layouts live in kvarts-wmd (listening to KWin's org.kde.keyboard signals, not polling); power actions in a separate kvarts-sessiond, not wmd (session is not window management).
- A test fails the build when a package or control runs processes, opens sockets or uses D-Bus; it is the enforcement, not code review.
- Each UI slot (panel, launcher, notifications, wallpaper) is kvarts-slot@<slot>.service running the same shell/kvarts/shell.qml with KVARTS_SLOT; KVARTS_SLOT=panel,wallpaper merges slots, all = the old single process. kvarts-shell.service is gone.
- Shell.launcher / toggleLauncher moved to a new daemon kvarts-shelld (shell.sock). It also hears the launcher shortcut on wm.sock itself, so Meta+Space works when the panel is dead. The CLI is kvarts-ctl launcher; quickshell ipc call ui launcher no longer exists.
- Failure policy: systemd counts crashes (StartLimitBurst=4 per 60 s, OnFailure=kvarts-slot-failed@), the panel host reports QML load errors, slots send a heartbeat every 2 s (silence 12 s = SIGKILL, second hang in 10 min disables). shelld writes ~/.local/state/kvarts/disabled.toml, configd resolves a disabled package like an unrunnable one (slots.<slot>.disabled = true), shelld restarts only that slot when slots.<slot> changes. A failing default package is never disabled: notify and stop.
- Wallpaper stays its own process: image decoders and shader transitions are the likeliest to crash or hang. Memory in the VM: one process 399 MB PSS, four processes about 625 MB PSS (wallpaper alone 257-316 MB).

## Watch out
- `panels.kvarts.position` is `scope = "monitor"`: an own value in profiles/<p>/monitors/<id>.toml silently wins over the "All monitors" value, so changing it there looks like it does nothing.
- Settings stages edits: nothing changes on the desktop until Save.

In the code: crates/kvarts-config/src/store.rs (MOVED), packages/panels/kvarts/settings.toml, vm/ (run-vm.sh, ssh.sh; QMP socket ~/vm/qmp.sock for screendump and input-send-event clicks).
- Code is written by Sonnet/Haiku subagents with the main session acting as architect; subagent QML is unverified until it runs in the VM (one forgot `import Quickshell` in a singleton and the whole shell failed to load).
- Changing panel position over config.sock while a Settings window is open: Settings may write its own copy back on save (suspected, not proven).

In the code: crates/kvarts-proto (Layouts, Kill, SessionCommand), crates/kvarts-wmd/src/keyboard.rs, crates/kvarts-sessiond, shell/qml/Kvarts/{Keyboard,Session}.qml, test ui_does_not_talk_to_the_system in crates/kvarts-i18n/src/main.rs, docs/ARCHITECTURE.md "API бэкенда".
- systemd's start limit counts manual restarts too; restart_slot in shelld runs reset-failed first. Plain systemctl restart six times in a row hits the limit and OnFailure then disables a healthy package.
- Quickshell turns SIGSEGV into exit 255 and prints its own 'crashed within 10 seconds' line; do not mistake it for the package's error (shelld only reports journal lines that mention a .qml file).
- Notification actions close the notification (notifyd Invoke removes it): after Details the Enable again button is gone, Settings has the same button.
- Runtime errors inside a live package (a throwing handler) are only logged, Quickshell gives no hook; only load errors, crashes, exits and hangs disable.
- The VM may be in use by the user: notifications with actions get clicked by them.
- A slot process (panel, launcher) keeps the environment it was started with, so a proxy put into the systemd user environment never reaches programs launched from the panel or launcher. Apps.run() passes Network.launchEnv (kvarts-netd's snapshot) to execDetached; the launcher and TaskMenu must call Apps.run, not entry.execute().
- A QML singleton is created on first use: Network connected only when Apps.run first touched it, so launchEnv was still empty at the first launch. shell/kvarts/shell.qml reads Network.launchEnv at start for that reason.
- dbus-broker hands every UpdateActivationEnvironment on to systemd. Writing empty values to D-Bus after systemd's UnsetEnvironment brought the variables back as empty strings; D-Bus goes first, then a wait (400 ms), then the systemd unset.
- Credentials never go on a command line (ps): environment through the buses (SetEnvironment, UpdateActivationEnvironment), dconf via 'dconf load' on stdin, curl via -K -, git/npm/pip files edited directly. The record of what netd wrote keeps a fingerprint, not the value.
- zstat in zsh takes one element with -A: use -H and read ino/mtime/size. The shells compare the inode of proxy.env, because netd replaces it by rename.
- QEMU user networking accepts a TCP connection to any address: an unreachable-proxy test needs a closed local port (127.0.0.1:9), not 10.x.
- Tests of apply_files must never use the real gsettings (Paths.gnome = false), or they write the developer's dconf.

In the code: crates/kvarts-netd/src/main.rs (apply_session_env, apply_files), crates/kvarts-netd/src/targets.rs (reconcile), shell/qml/Kvarts/Apps.qml, shell/kvarts/shell.qml.
