---
title: "Hiding from screen sharing sits in one unfolding row of the taskbar menu, and its global look has a Privacy settings page"
author: Kvarts
date: 2026-12-23
branch: architecture
cost: { minutes: 156, tokens: 1818150 }
id: l-bc405f34
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/ContextMenu.qml
  - settings/42-hidden.toml
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-configd/src/main.rs
  - crates/kvarts-filed/src/main.rs
  - crates/kvarts-ipc/src/lib.rs
  - crates/kvarts-wmd/src/main.rs
  - docs/ARCHITECTURE.md
  - docs/CUSTOMIZING.md
  - i18n/ru.po
---

## Decided
The user wanted the hiding choices in a dropdown and a global choice of how windows are hidden. The global choice already existed but nobody found it at the bottom of the notifications page, so it got a page of its own. Unfolding is a feature of the shared right-click menu, not of the taskbar menu, so any menu can use it.

In the code: a row `{ text, value, rows }` in `shell/qml/Kvarts/Controls/ContextMenu.qml`; page `privacy` in `settings/42-hidden.toml`.
Snapping to halves and quarters was abrupt because KWin's own maximise animation reacts only to maximising. Our scripted effect animates every noticeable change of size and replaces the stock one; the two must never run together. An interrupted animation continues from where the window is seen.
The login screen used a copy of the monitor settings made at the last apply, so the brightness of the HDR monitor jumped by about 4 % when the desktop took over. The session now passes on brightness, HDR and wide colour only, and the login screen accepts them within limits and for monitors it already knows.
In the code: kwin/stretch, scripts/kvarts-kwinfx, scripts/kvarts-greeter (tell_screens, hear_screens), kvarts-greeter-screens.path, /var/lib/kvarts-greeter/screens.json.
After an arrow took a snapped window to the next monitor, the next arrow threw it back: KWin moves the window but leaves the place it returns to on the old monitor. Our steps now move that place to the same spot on the new monitor, before and after each step.
In the code: restoreHere() in kwin/mouse/kvarts-mouse.cpp; reproduced in a nested KWin with two outputs (Right, Right, Right).
The password agent tells a small window manager plugin when a request starts and ends; the plugin remembers the layout and Caps Lock and restores both, also when the agent crashes. It is told by the agent, not by the password window, so it works with every password window package.
In the code: `kwin/password/kvarts-password.cpp`, `crates/kvarts-authd/src/main.rs`, `crates/kvarts-authd/src/keys.rs`, `settings/42-polkit.toml`, D-Bus org.kvarts.PasswordKeyboard.Hold(b).
The bar was limited to the screen but its contents were not, so icons ran past the edge. Now the task list gets what the other parts leave: the gap goes first, then titles shorten, then icons shrink. There is no smallest size, so the bar always fits. Room is counted for the floating bar even while it is stretched, so icons do not change size when a window touches the bar.
In the code: `taskRoom`, `taskCell`, `taskScale` in `packages/panels/kvarts/Main.qml`; button width in `packages/panels/classic/Main.qml`.
While the launcher is open it is on the panel's own layer, not the topmost one. The panel's menus and window previews then lie above it and take their clicks, also over a fullscreen window. While it closes it moves to the topmost layer, so its fade-out is seen over a fullscreen window that has just got the keyboard back.
In the code: `WlrLayershell.layer` in packages/launchers/kvarts/Main.qml. KWin 6.8 layer numbers (`window.layer` in a script): panel 3, active fullscreen 5, popups 6, Overlay 9.
The screenshot editor's search button writes a small local page that holds the picture and submits it to Google Lens as a form, and opens that page in the default browser. The search then runs in the user's own browser session. One click, no notice and no setting: the user asked for exactly that. It is a shared call, so the file manager or the clipboard history can use it later.

In the code: `crates/kvarts-wmd/src/search.rs`, D-Bus `org.kvarts.Capture.SearchPage`, `kvarts-shot search <png>`, `Capture.searchImage(png)`.
Archives are listed and unpacked by bsdtar, but one whose format is a plain file list (mtree) is refused, in the file manager and when a package is installed. Such a list can say "take the contents from /home/…", and unpacking it copies the user's own files into the result.
Changes inside an archive are refused; it is browsed like a folder and files are copied out.
In the code: `archive.rs` in kvarts-filed (`FORMAT`, `is_tar`), `check_archive` in kvarts-config.
The user saw the shelf jerk hard while dragging it. The window itself followed the pointer, but the pointer was counted from that window's corner, and the compositor moves a window with a delay, so the place ran back and forth. Now the window covers the screen and stands still, only the card gets clicks, and the folded tab is a small window of its own.
The user expects the shelf to follow Super + left / right button like any window. The bindings belong to our own KWin effect, which takes the click, and KWin refuses to move a layer window. So the effect says "move", "resize", "close" and "end" and the shell moves the card. It is a shared element, because any other card on a layer needs the same.
Resizing changes the width and the size of the pictures, and both are stored as the package's settings.
Any other window action over a shell layer is dropped, because it fell through to the active window: closing over the shelf could close the program behind it.

## Watch out
The settings window draws no list fields, so the per-program lists of the Privacy page are not visible there; programs are added from the taskbar menu.
To see a changed panel package in the hidden session, HOME must point to a copy: packages outside HOME's own folder are refused and the installed one is loaded instead, without the change.

In the code: `Kind::List` has no row in `crates/kvarts-settings/src/main.rs`; the refusal is the log line "is outside the allowed package directories".
That the brightness jump is the blink the user sees is the likely cause, not confirmed by eye. The login side works only after one `kvarts-greeter apply` with the password.
Screenshots of a nested KWin came as RGBA here, not BGRA.
KWin's own "Window to Next Screen" moves the place along correctly; only the repeated snapping arrow does not.
The lock screen and other programs' password windows (pinentry, askpass) are still served by the user's own script lock-reset-keyboard, which does not restore Caps Lock. If they move to the plugin, that script must go, or the two will save each other's state.
Checked with real key events in a nested KWin only.
Names clash silently in QML, both ways: in the kvarts panel plain `gap` is the item with that id, not the number (write `win.gap`); in the classic panel an id called `right` was read inside a button as its anchor, giving no width at all. The panel loads fine in both cases; only measuring showed it.
Every divider is counted, shown or not: whether one is shown depends on the task list, and counting only visible ones would make a loop.
Checked with up to 90 apps in a nested session by setting Apps.pinned and Windows.reported from a small test shell.
A fullscreen window is on top only while it is the active one; the launcher taking the keyboard is what brings the panel out. Any other full-screen overlay on Overlay hides the panel's menus in the same way.
A nested test session loads the installed packages, not the tree: PackageHost trusts only $HOME/.local/share/kvarts and /usr/share. Run it with a HOME whose .local/share/kvarts/builtin links to packages/.
- Google Lens has no official address for this; it is one constant in `search.rs`.
- Do not test against Google with an automated browser: after a few requests it answered "suspicious traffic" with a captcha. Point the form at a local server instead.
- An already running browser is not raised by KWin when it gets a new page, so the shell activates its window.
- The screenshot code uses `XDG_RUNTIME_DIR`, not `KVARTS_RUNTIME_DIR`: a nested test needs its own `XDG_RUNTIME_DIR`, or the editor opens on the real screen.
bsdtar names the format only with -vv, as an extra line that looks like a file: it has to be filtered out.
Never run "Empty Trash" in a nested test session: it empties the trash of every mounted disk, the user's real one too. Its live test is still missing.
Anything the user drags about should move inside a still window, never by changing the window's own margins under the pointer. A drag over the folded tab leaves it before the card appears, so the card is held open a moment longer. Dropping onto the folded tab was not tried with a real drag.
In the code: packages/shelves/kvarts/Main.qml, `mask: Region { item: card }`, `hold`, `tabDrop`.
The hover listener has to hang on the common parent: the card above it keeps hover to itself, and the end position was right while the way there was not followed. Count the steps in a test, not only the end.
A running KWin keeps the old effect until the next login.
In the code: kwin/mouse/kvarts-mouse.cpp (isSurface, tellSurface), Event::Surface, shell/qml/Kvarts/Controls/WindowDrag.qml.

## Tried and ruled out
Letting the login screen read the user's whole monitor file: it would trust a file any program of the user can write, and the user refuses anything that weakens the login.
Pressing Caps Lock through a virtual keyboard, as the user's own older script does: it needs access to /dev/uinput and waits 0.4 s for the new device.
Recognising our password window by its class in a window manager script: KWin sees it as "quickshell", like every other shell window.
Raising the panel to Overlay: not tried, because KWin gives every popup its own layer (6) under Overlay, whatever its parent's layer.
Uploading with curl and opening the address Google answers with: the upload works (303 with a results link), but in the browser the results stayed empty. Whether that was the missing session or robot detection was not settled.
Trusting the file extension: bsdtar guesses the format from the contents, so the list can be named .tar.gz.
Making the shelf a real window like the clipboard: it must never take the focus while something is dragged.
