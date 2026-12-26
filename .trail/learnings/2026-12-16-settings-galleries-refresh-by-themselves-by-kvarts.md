---
title: "Settings galleries refresh by themselves by watching their folders, only for the page on screen"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 74, tokens: 376802 }
id: l-182921f8
scope: repo
status: active
replaces: l-7bc49a58
src: agent
touches:
  - crates/kvarts-config/src/packages.rs
  - Cargo.lock
  - crates/kvarts-settings/Cargo.toml
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/src/watch.rs
  - shell/kvarts/modules/WidgetOptions.qml
  - shell/qml/Kvarts/Config.qml
  - kwin/scripts/kvarts-wm/contents/code/main.js
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-configd/src/main.rs
---

## Decided
Kernel file events on the folders behind the visible galleries, in a sleeping thread; it waits for a short silence, makes wallpaper thumbnails itself, then only the gallery rows are redrawn. The user wanted no performance cost. A folder that does not exist yet is noticed through its parent.
One colour picker look in two places (Settings and the desktop widget options); both ask kvarts-wmd for the eyedropper, which calls KWin's picker and answers every client with the picked colour.
Plan only, nothing built: because the user asked for every control to update in real time without costing performance, split a change into a preview stage while dragging (shell and widgets only, nothing written and no external commands, because disk writes and reconfiguring other apps per mouse move would stutter) and a save stage on release or on Save. Settings keeps Save and Cancel so that a preview can be undone.
Every change has a preview stage and a save stage. Settings sends unsaved values to the shell through a temporary channel in the config daemon, at most once per frame, because writing to disk or running apply commands per mouse move would stutter. The preview is dropped when Settings disconnects, so a crash cannot leave unsaved colours on screen.
When changing the KWin script, run it in a nested KWin and check the journal for script errors. A syntax check passes on a renamed function that is still referenced, and no test loads the script.
Judge the install by the state after the restarts, not by the first errors, because files are copied one by one while the running shell reloads itself, so it can see a new module that uses a control not listed yet. Check the window-list script over D-Bus with a typed call and by watching window events arrive.

## Tried and ruled out
Rescanning on a timer costs work while nothing changes. Checking by screenshot of the host's active window captured the user's other windows instead of Settings; do not do that. A temporary debug line run under a virtual nested KWin worked.
Running busctl from Settings and from the QML control worked but failed the architecture tests: UI talks to the system only through the backend daemons and the Kvarts QML module.
Asking with qdbus6 whether the window-list script is loaded answered false while it was running and sending updates, so that answer is not used.

## Watch out
The list of watched folders must stay in step with what the gallery scan reads. Scroll position after a refresh was not checked by eye. A package bringing its own settings section still needs a restart of Settings.

In the code: watch_dirs beside cards in crates/kvarts-config/src/packages.rs, crates/kvarts-settings/src/watch.rs, packages_changed in the settings main.rs. Nested check: dbus-run-session kwin_wayland --virtual --no-lockscreen --exit-with-session <script>.
The notation conversion exists twice (Rust for Settings, JS for QML) and must be kept in step. The eyedropper click itself was not tested: it needs a real click on a real screen. Widget option rows are rebuilt on every value change, so picker state is kept by the options window and the colour is stored on mouse release.

In the code: `Command::PickColor` / `Event::ColorPicked`, `crates/kvarts-wmd/src/pick.rs`, `crates/kvarts-settings/src/color.rs`, `shell/qml/Kvarts/Controls/colors.js`, test `ui_does_not_talk_to_the_system`.
Widget colour is stored on release because the widget options window rebuilds all its rows on every value change, which would break a drag; fix that before making it live. Settings values reach the shell only after Save, because they are held as pending in Settings, so live preview needs a temporary, unsaved value channel through the config daemon.

In the code: `shell/kvarts/modules/WidgetOptions.qml` (`shown` filter used as Repeater model), `ColorPicker.qml` (`onReleased: commit`), `ConfigCommand` has no preview command, `Theme.qml` reads `Config.get`.
Keys that are heavy or harmful to preview (package picks, theme name, language, mouse device, displays, wallpaper rotation, anything that needs apply) are left out on purpose, because a preview would restart slots or reconfigure other programs; a new such key must be added to the exclusion rule. Shell slots are refused the preview command, otherwise a package could fake settings. Option rows in the widget window must stay alive across value changes, because rebuilding them breaks a drag.

In the code: `crates/kvarts-config/src/preview.rs`, `crates/kvarts-settings/src/preview.rs`, `shell/qml/Kvarts/Config.qml`, `shell/kvarts/modules/WidgetOptions.qml`.
- A runtime error in the script shows in the daemon's log only as "script vanished, reloading" every few seconds; the error text goes to the user journal under the nested kwin_wayland process, not to that KWin's redirected stderr.
- Top-level const values are not hoisted: declare them above the functions that run during start.
- To click inside a hidden nested KWin, a small client of the org_kde_kwin_fake_input protocol works when KWIN_WAYLAND_NO_PERMISSION_CHECKS=1; ydotool would move the real pointer.

In the code: kwin/scripts/kvarts-wm/contents/code/main.js; journalctl --user | grep main.js
A "is not a type" error stamped before the slot's restart is the copy race; only an error after the restart is real.

In the code: `session/install.sh`; `busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting isScriptLoaded s kvarts-wm`.
