---
title: "New widget abilities should be shared APIs, and an internet address list cannot protect anyone"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 44, tokens: 370694 }
id: l-d1a4c1dd
scope: repo
status: active
src: agent
touches:
  - docs/WIDGET-API.md
  - crates/kvarts-shelld/src/picker.rs
  - docs/ARCHITECTURE.md
  - crates/kvarts-ipc/src/lib.rs
  - session/install.sh
  - Cargo.lock
  - crates/kvarts-config/src/check.rs
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-dialog/Cargo.toml
  - crates/kvarts-dialog/src/lib.rs
---

## Decided
- File, font, app and icon pickers are proposed as shared APIs like the colour picker, not code inside the widget options window, because other parts of the shell can use them.
- Package checking with readable errors is proposed before the other additions, because option mistakes only reach a service's stderr where widget authors do not see them.
In the code: docs/WIDGET-API.md; crates/kvarts-shelld/src/picker.rs.
The install copies the shared QML module first and the shell second. A running shell reloads as soon as its own files change, so anything new it imports must already be in place.
Font choosing goes through the same single request queue and host as colour choosing, with a kind on each request, so later app and icon pickers can join it instead of adding their own.
- Settings ask the shell for colour and font windows and keep a typeable field beside them, because without a running shell there is no window.
- Settings open the system file dialog through the shared dialog crate and not through shelld, because it is the same code shelld runs for packages and Settings must work without the shell.
- The shell asks for files through FilePick, because spawning the settings binary only to show a dialog was a second implementation of the same thing.
In the code: crates/kvarts-settings/src/pick.rs, crates/kvarts-dialog, shell/qml/Kvarts/FilePick.qml.
- Font, application and icon windows share one frame (header, search, list, OK and Cancel), because three copies would be the duplicate the project rules forbid.
- Icon names come from kvarts-ctl, because QML cannot list an icon theme.

## Watch out
- A list of allowed internet addresses for widgets cannot be real protection: all widgets run in the wallpaper process, services cannot tell them apart, and their code can reach the network itself. Do not promise it to users.
In the code: docs/ARCHITECTURE.md section 6; crates/kvarts-ipc/src/lib.rs identifies only the slot.
Read the journal after installing, from the moment the install started. An error followed by "Configuration Loaded" may still be a real ordering problem.
In the code: session/install.sh (the `put` lines for shell/qml and shell/kvarts).
In an offscreen test without the settings daemon the colour window shows only its header and buttons: swappable parts are not built until the configuration is ready. That is not a regression; the old window does the same.
In the code: crates/kvarts-shelld/src/picker.rs, shell/kvarts/modules/{Pickers,ColorWindow,FontWindow,PackageHost}.qml.
- Looking an icon up from a binding must not reassign the queue it reads: that re-runs the binding from inside itself (binding loop warnings for every missing icon), so the queue is changed in place.
- A list whose model arrives after the window opens has to scroll to the chosen item when the list appears, because at creation it is still empty.
In the code: shell/kvarts/modules/PickWindow.qml, crates/kvarts-ctl/src/icons.rs (--list), shell/qml/Kvarts/Icons.qml.

## Tried and ruled out
Shell first, module later: on a live session a newly added control was reported as "is not a type" in every shell process until a later reload repaired it. Tests and the build could not show it.
Writing each font's name in its own letters: symbol fonts turn their own name into unreadable glyphs, so the name is in the interface font with a sample beside it.
