---
title: "The wallpaper window must be named desktop, or Overview has nothing to draw under the windows"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 28, tokens: 396927 }
id: l-4c25d744
scope: repo
status: active
src: agent
touches:
  - shell/kvarts/modules/Wallpaper.qml
  - session/install.sh
  - kwin/scripts/kvarts-wm/contents/code/main.js
  - shell/qml/Kvarts/Controls/ContextMenu.qml
  - packages/launchers/kvarts/Main.qml
---

## Decided
The wallpaper's layer-shell window is named "desktop". KWin takes the window type from that name, and Overview (Meta+Tab) draws the desktop window blurred behind the windows.
Super opens the launcher, like Meta+Space. The shortcuts file is shared with Plasma, where Super belongs to Plasma's menu, and KWin refuses a key that is already taken. The session script takes it away before KWin starts and gives it back on exit, deleting the Kvarts entry so it cannot grab the key in Plasma.
The tray application menu opens in a popup as tall as a menu may get, and only the card inside changes height, because a popup resized under the pointer is stretched by the compositor and lags. The rest of the window takes no input, so that a click there does not land on the menu.
- Chosen keys are stored in Kvarts settings and a daemon applies them to KWin's global shortcut service over D-Bus, because the user wanted any key for Kvarts, window and own-command actions, and KWin refuses to register a key another action holds.
- The key file is shared with Plasma, so every key taken from another action is remembered and written back after KWin has exited.
In the code: `crates/kvarts-keys`, `crates/kvarts-wmd/src/keys.rs`, `settings/75-shortcuts.toml`, `kvarts-wmd restore-keys` in the unit's ExecStopPost, state in `shortcuts-saved.json`.
- The app menu leaves the taskbar's reserved zone free: over a fullscreen window a click on the bar only closed the menu, focus went back and the bar hid again.
- Windows programs have no desktop file, so the window daemon takes the icon out of the running exe, keeping only the largest picture because Qt shows the first one (16 px).
In the code: `packages/launchers/kvarts/Main.qml` (ExclusionMode.Normal), `crates/kvarts-wmd/src/exeicon.rs`, needs `icoextract`.

## Tried and ruled out
With the own name "kvarts-wallpaper" KWin treated it as a normal window: Overview showed no wallpaper, stuttered, and logged "No QSGTexture provided from updateSampledImage()" every frame (363 per opening, 0 after).
Unbinding Plasma's Super for good: the same machine also runs Plasma, which must keep working.
- Reading the original value again on each re-apply: KWin writes the key file with a delay, so the second read returned our own change and restore left the Plasma launcher unbound. The first saved value is kept until the session ends.
- A Plasma-keys block in the session start script for the lone Super key: replaced by this general mechanism.
- Moving the panel to the overlay layer while the menu is open, even delayed: KWin keeps the older surface underneath.
- White menu bar in VSCodium with the native title bar: GTK theme, GTK_THEME, window.systemColorTheme, force-dark-mode, gtk-version and ui-toolkit flags all left it light. Only the custom title bar setting of the app avoids that bar.

## Watch out
Quickshell did not reload by itself after the module file changed; touching shell.qml made it reload.

In the code: WlrLayershell.namespace in shell/kvarts/modules/Wallpaper.qml.
The session script is a copy in /usr/local/bin, not a symlink: a change needs session/install.sh (or installing that one file) and a new login. If the window script reloads while Plasma still holds the key, KWin saves "none" for the Kvarts entry and Super stays dead until that entry is deleted.

In the code: PLASMA_KEYS in session/install.sh's companion session/kvarts-session; registerShortcut in kwin/scripts/kvarts-wm/contents/code/main.js.
Beside a vertical panel the card is placed at the icon by hand, because the popup is centred on the whole panel. Clicks in the empty part of the window have not been tried, because a hidden session has no real pointer.

In the code: `roomy` in shell/qml/Kvarts/Controls/ContextMenu.qml.
- The KWin script is symlinked into the live session and no longer registers keys, so it must be deployed together with the new daemon, otherwise a reload or relogin leaves no Kvarts keys.
- Real key presses can be tested in the hidden session with a small org_kde_kwin_fake_input client and KWIN_WAYLAND_NO_PERMISSION_CHECKS=1. Never use uinput tools, they type on the host.
- A recorded key appears as a new chip that moves the add button, so a second click at the same spot removes the key just recorded.
In the code: `KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KVARTS_DEV_HOOK=hook.sh scripts/kvarts-dev virtual` with `--no-global-shortcuts` removed from the script.
