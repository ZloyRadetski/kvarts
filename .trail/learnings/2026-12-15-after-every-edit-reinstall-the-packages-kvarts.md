---
title: "After every edit, reinstall the packages on the host right away, without being asked"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 20, tokens: 265131 }
id: l-a448de7e
scope: repo
status: active
src: agent
touches:
  - session/install.sh
  - Cargo.lock
  - crates/kvarts-clipd/src/main.rs
  - crates/kvarts-config/src/grants.rs
  - crates/kvarts-config/src/manifest.rs
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-config/src/slots.rs
  - crates/kvarts-ctl/src/main.rs
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-settings/src/main.rs
---

## Decided
After any change to packages, shaders, QML or settings, run the install straight away so the user sees the result on their own machine. Do not wait to be asked and do not just say "reinstall it yourself".
After an edit is installed on the host, commit it straight away in a small commit, because the user wants changes not to pile up in the working tree (they asked on 2026-12-15 after 15 files had piled up).
The helper that wl-paste runs for each copy sends its text to the clipboard daemon, then waits for the daemon's reply (up to 1 s) before exiting, because the socket server writes its snapshot first and only then starts reading. A client that leaves right after writing makes that first write fail, and the command is dropped without any error.
The clipboard history is a free window the user can move, with nothing dimmed behind it, because the user asked for it that way (the session menu stays dimmed). It opens centred until moved, then stays where it was left; a click beside it still closes it.
Place and size of the clipboard window are kept per screen in a small file in the user's state folder, because they are state the user never edits on a Settings page, and settings values go through the schema and profiles (a profile switch would move the window). Resizing and Super + drag were added on the user's request.
The window is a full-screen layer on one screen. To move it to another monitor the package sets the shared `Shell.output`; the host's binding then rebuilds the window on that screen. The screen is chosen as the nearest one to the card's centre, because monitors of different heights leave corners that belong to no screen.

## Watch out
The host install copies files (no symlinks into the repo), so an edit does nothing until it is reinstalled. The user had to ask for this after an ink splash fix.

In the code: `KVARTS_NO_ROOT=1 session/install.sh >install.log 2>&1`; a shader change also needs `/usr/lib/qt6/bin/qsb --qt6 -o x.frag.qsb x.frag` first (qsb is not in PATH).
Leave out install.log, build.log and screenshots, otherwise logs end up in history.
In the code: `git add <files> && git commit`, after `session/install.sh`.
A copy that changes nothing (same text as the top item) gets no reply, so the helper ends by the timeout. History is never read by packages without the "clipboard" permission, and only pinned items go to disk.
In the code: crates/kvarts-clipd/src/main.rs, fn push; the server side is client() in crates/kvarts-ipc/src/lib.rs.
The window is still a full-screen transparent layer, so clicks cannot reach other windows while it is open. Click-through and a position kept across sessions were offered but not chosen yet.
In the code: packages/clipboard/kvarts/Main.qml (card position, drag area on the title).
The file is written only after a real move or resize, never on open or close. Saved positions are clamped into the screen, so a smaller resolution cannot hide the window.
In the code: packages/clipboard/kvarts/Main.qml (remember, arrange); file ~/.local/state/kvarts/clipboard-window.json.
Super + middle click and a screen switch both end in `closed`; a flag (`moving`) tells them apart. The image preview needs an explicit width: with only `sourceSize.height` set the width was 0.
In the code: packages/clipboard/kvarts/Main.qml (settle, onClosed), shell/kvarts/shell.qml (follow Binding).

## Tried and ruled out
Fire-and-forget write then exit: the history stayed empty although the watcher ran and the push returned 0.
The first version copied the session menu, centred and dimmed; the user rejected it, otherwise it would have stayed.
Config.set with a new key: not tried in full; it would need a schema field for something that has no page, otherwise it is not accepted as a setting.
Setting `screen` on the window directly: the old surface sends `closed`, the host rebuilds the window on the old output, and my own "closed by KWin" handler also closed the clipboard, so the window just vanished.
Choosing the screen by "the centre lies inside its rectangle": with the second monitor 381 px higher the centre fell in no rectangle.
