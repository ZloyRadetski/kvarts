---
title: "The desktop starts in three waves, and nothing of the user's runs before the password"
author: Kvarts
date: 2026-12-23
branch: architecture
cost: { minutes: 186, tokens: 1968224 }
id: l-1b0c2ea1
scope: repo
status: active
src: agent
touches:
  - session/systemd/kvarts-session.target
  - crates/kvarts-ctl/src/main.rs
  - shell/greeter/Screens.qml
  - crates/kvarts-shelld/src/main.rs
  - docs/CUSTOMIZING.md
  - gtk/common.css
  - gtk/gtk3.css
  - gtk/gtk4.css
  - packaging/arch/PKGBUILD
  - scripts/kvarts-look
---

## Decided
At login only what the desktop needs to appear starts at once; the launcher, search, clipboard and others follow once it is on the screen, and the user's autostart programs come last. The login screen fades into a copy of the desktop wallpaper before it leaves.
In the code: `session/systemd/kvarts-session.target`, then `session/systemd/kvarts-desktop-ready.service` (`wait-desktop` in `crates/kvarts-ctl/src/main.rs`) starts `kvarts-late.target` and `kvarts-autostart.target`. The copy is made by `scripts/kvarts-greeter` (`desktop_pictures`) and shown by `shell/greeter/Screens.qml`.
The feature is off by default. The list is written a few seconds after windows change, not at logout: it survives a power cut, and closing the session cannot empty it, because writing stops as soon as the session is ending and until the list was read after login.
Only desktop file ids and places are stored, no titles and no command lines, as those can hold passwords. In a terminal only programs with a description file come back (Claude first), with an id checked for safe characters.
Programs open one at a time, each after the previous one has a window and the processor is free.
In the code: `crates/kvarts-wmd/src/reopen.rs`, `restore/ghostty.toml`, `restore/claude.toml`, `session/systemd/kvarts-reopen.service`, `Command::Expect` in `crates/kvarts-proto/src/lib.rs`, placement in `kwin/scripts/kvarts-wm/contents/code/main.js`.
The feature is off by default. The list is written a few seconds after windows change, not at logout: it survives a power cut, and closing the session cannot empty it, because writing stops as soon as the session is ending and does not begin until the list was read after login.
In the code: `crates/kvarts-wmd/src/reopen.rs`, `restore/ghostty.toml`, `restore/claude.toml`, `session/systemd/kvarts-reopen.service`, `crates/kvarts-proto/src/lib.rs` (Command::Expect), `kwin/scripts/kvarts-wm/contents/code/main.js` (places).
The real file manager window is checked in a hidden nested session: a copy of the shell gets its own start file that opens the window, calls its functions on a timer and prints the state. It covers navigation, scrolling to the selection and the properties window without touching the user's desktop.

After Back or Up the folder just left is selected only in the file manager. In the open/save dialog a selection is the answer given to the program, so nothing is selected there by itself.

In the code: `scripts/kvarts-dev virtual` with `KVARTS_DEV_HOOK=<script>` and `KVARTS_CONFIG_DIR=<dir>`; the script starts `target/release/kvarts-filed`, then `KVARTS_SLOT=file-manager quickshell -p <copy of shell/kvarts>`. `FileManagerWindow` takes `builtin` and `winSpec: ({ id: 1, startDir: "/", selectPath: "" })`.
A hidden window is excluded by KWin itself, so there is no moment when it is seen before we react: a window rule covers programs that are always hidden and password managers, and the script covers one window hidden by hand.
In the code: `crates/kvarts-wmd/src/hide.rs` writes the `kvarts-hidden` group of kwinrulesrc (`excludefromcapture`, rule 3 = apply initially); `kwin/scripts/kvarts-wm` sets `excludeFromCapture`.
The hotkey calls an action our window script registers. Its name must start with "Window ", because our mouse effect uses that to act on the window under the pointer.
In the code: `registerShortcut("Window Hide From Screen Sharing", …)` in `kwin/scripts/kvarts-wm/contents/code/main.js`, used by `keys.win_hide`.
KWin keeps the window out of the picture all the time; our effect only adds a shape at its place in the stacking order. If the effect is missing or fails, nothing is shown rather than the window. The blur is made of a few averages taken once a second, not a filter, so text cannot be sharpened back.
Two causes of black, two fixes. Between the login screen's KWin and the user's KWin the last program lets go of the graphics card and the kernel shows its empty console: the login screen leaves a child for 8 seconds that only keeps the card open. Then the user's KWin draws black until the wallpaper's window comes: a KWin plugin shows a ready copy of the wallpaper until then, 5 seconds at most.
Menus that change their rows keep a window of fixed size, and the card changes inside it.
End the login screen's compositor before its window, never the other way round: the last frame drawn stays on the monitors until the user's session draws, so it has to be the wallpaper. Hide the pointer until it is moved, because a new compositor puts it in the middle, and fade the ready copy of the wallpaper on all monitors together.
Show the wallpaper only after the right password: a blurred one behind the password field would look smoother but shows the user's picture to anybody at the screen.
In the code: `Greetd.launch(..., false)` and `onLaunched` in `shell/greeter/shell.qml`, `ui()` in `scripts/kvarts-greeter`, `kwin/curtain/kvarts-curtain.cpp`.

## Tried and ruled out
- Starting the session locked before the password, and warming up user services before it: the user refused anything that harms security.
- Everything in one target: five Quickshells, eleven services and the autostart programs started within 30 ms, and the Quickshells then waited about 0.9 s for KWin (about 10 ms on a warm system).
Low disk priority for the programs: it is inherited for their whole life, and nothing gives it back. Only the processor share is lowered, and returned at the end.
Asking the terminal which tab is in which window: Ghostty has no such call, so shells are paired with windows by age, and extra tabs become windows.
Reading all desktop files at each write: found ids are kept instead, so the check once a minute stays cheap.
Running without a portal: the window appeared only after about 18 seconds, the time limit cut the run in the middle, and it looked like a hang in the Up button. A small program that owns `org.freedesktop.portal.Desktop` on the session bus removes the wait.

Closing the properties of the home folder to test that counting stops: with a warm disk cache it was counted in under a second, before the window closed. `/` is big enough.
Following draft Wayland protocols for a program's own request to be hidden: no accepted standard yet, so only a place for it is kept in the order (user's choice, program's request, password managers, visible).
KWin 6.8.4's "Window Exclude From Screenshots and Screen Recordings": the text is in libkwin, but the running KWin's list of actions does not have it, so a key or button bound to it does nothing and says nothing.
Switching the native exclusion off for windows the effect covers: any failure, or a KWin update before the rebuild, would show the window.
A KWin effect for the picture: effects are loaded one by one, probably while frames are already drawn; plugins come first (not measured).
Starting the user's session before the password: rejected earlier for security.
Only keeping the graphics card open between the two compositors: it holds whatever was drawn last, and that was an empty frame. Measured with a fake greetd: the window was gone 36 ms before the compositor quit.

## Watch out
- systemd orders a target after everything it Wants. The waiting service needs `After=kvarts-session.target`, or the portals wait for its delays too.
- The fallback in `crates/kvarts-shelld/src/main.rs` that reveals the shell was 900 ms, which ran out before the slots had loaded at login, so the shared entrance animation never played. It is 6 s now.
- The wallpaper copy on the login screen is refreshed only by `kvarts-greeter apply`, and anyone who turns the computer on can see it.
- Not yet seen on a real login when this was written: whether the last login frame stays on NVIDIA while KWin changes over.
In the nested test session GTK and Qt programs wait about 25 seconds for the desktop portal, so no window appears; own the name org.freedesktop.portal.Desktop with a stub. Do not stop `scripts/kvarts-dev` with timeout before its hook ended: the hidden KWin stays, keeps the socket kvdev and ignores a normal stop, and the next run silently has no windows.
In the nested test session GTK and Qt programs wait about 25 seconds for the desktop portal, so no window appears; own the name org.freedesktop.portal.Desktop with a stub. Do not cut `scripts/kvarts-dev` short with timeout: the hidden KWin stays, keeps the socket kvdev and ignores a normal stop, and the next run silently has no windows.
`grabToImage` on the window's `contentItem` saved nothing; on its first child it works.

A nested run cut by a time limit leaves a hidden `kwin_wayland --socket kvdev` that blocks later runs. Stop only the one you started.
- Sharing that very window still shows it; the share picker warns about it.
- The window frame is excluded together with the window, so its crossed-eye mark can never be checked with a screenshot.
- Notification windows must keep the layer name "utility", or the script does not recognise them and they are not hidden.
- kwinrulesrc now has two writers of ours: `scripts/kvarts-wmdeco` and `hide.rs`.
- In a hidden test session a panel popup opened without a real click closes at once, because it grabs focus; turn the grab off in the test copy only.
Before binding a KWin action, look for its name in `org.kde.kglobalaccel.Component.shortcutNames` of the running session; finding it in the library is not enough.
- Damage of an excluded window wakes a capture but adds nothing to its repaint region: the effect has to add the old and new rectangle itself, or the shape stays behind when the window moves.
- The pointer is painted after all windows inside the scene, so a shape drawn after the last window must be followed by painting the overlay again.
- Captures are recognised by a view without a backend output.

In the code: kwin/veil/kvarts-veil.cpp, crates/kvarts-wmd/src/hide.rs
The nested tests cover the plugin and the copy, not the handover between two KWins on the real card: only a real login shows it. The hold rests on reading the NVIDIA driver source (it leaves the picture alone when its framebuffer console is on, nvidia_drm fbdev=Y).
The holder must give up DRM master at once, or the user's KWin could not take the screen.
Changes to the login screen reach the system only through its apply command, which asks for the password.

In the code: scripts/kvarts-greeter hold_picture; kwin/curtain; shell/kvarts/modules/Wallpaper.qml keepCopy; ContextMenu.qml.
The host's output pipe is handed to the child that holds the card, or the host can die of a closed pipe before its compositor. The host may still write its cache while the temporary home is removed: an error there would show the login screen a second time, so cleanup errors are ignored.
KWin hides the pointer by itself when there is no mouse, so a virtual KWin says "hidden" with or without the curtain.
