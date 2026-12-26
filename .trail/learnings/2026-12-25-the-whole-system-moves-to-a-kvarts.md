---
title: "The whole system moves to a drawing-sheet look with cut corners, and only the look may change"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 220, tokens: 3141177 }
id: l-554e0cbc
scope: repo
status: active
src: agent
touches:
  - docs/STYLE.md
  - scripts/kvarts-dev
  - docs/DESIGN.md
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-wmd/src/main.rs
  - crates/kvarts-wmd/src/menu.rs
  - gtk/module4/kvarts-menu.c
  - kwin/scripts/kvarts-wm/contents/code/main.js
  - kwin/veil/kvarts-veil.cpp
  - session/install.sh
---

## Decided
- The user chose the look of Ryoku's Lithic settings for everything Kvarts draws, including the taskbar menus. This replaces two earlier wishes: near-black instead of charcoal (charcoal stays as a second theme), and bold grotesque titles instead of the serif.
- Latin words, Roman numerals and our own busts stand where Ryoku has kanji. Nothing shown is invented data.
- The user's hard rule: all settings stay the same. No key, page or action is lost or renamed, and no new rows are added.
- Cutting corners is a yes/no value of the theme; the existing corner radius setting decides the size of the cut.

In the code: docs/STYLE.md (§10 decisions, §11 contract between Theme.qml and kit.slint), theme.shape.cut, theme.shape.latin, theme.shape.radius.
- Every nested test session runs in a sandbox with its own processes, without the user's session bus, systemd or system bus, and with throw-away writes to the user's settings folders. The development script starts itself in it.
- Cause of the lost session on 2026-12-25: a program that a nested window manager starts does not have that window manager as its parent. It is handed over to the user's own systemd, so ending "the parent" sent a stop signal to systemd, which closed the whole graphical session with every program in it.

In the code: scripts/kvarts-sandbox <command>, used by scripts/kvarts-dev; the line was `kill $PPID` in the hook of a bare `kwin_wayland ... inner.sh`.
The glide that smooths a resize runs only for one single jump of the frame. A quick row of changes is treated as a pull by the program itself and is left alone.
In the code: kwin/stretch/contents/code/main.js, `pulled()`, PULL = 150 ms, PULLED = 2 changes.
- The splash stops drawing before the login manager starts, but its last frame stays on the monitors. The login screen's window manager starts with that same frame and fades into the login scene; only then the splash quits. So the mark never disappears between the two.
- The graphics driver goes into the initramfs. The splash used to start on the firmware's framebuffer, and the real driver came about six seconds later from the disk and took the screen away: that was the flicker.
- Every step is allowed to fail and then the splash quits as it always did: no login screen, a crashed login manager, no picture.
- The unlock effect freezes the closed lock screen until the session is really unlocked, and only then opens it in dots. The desktop is never drawn while locked.
- Login, lock and splash share one dot grid (144 dots per screen height), so each goes on from where the other stopped.

In the code: `scripts/kvarts-greeter` (`splash-hold`, `splash-end`, `UNITS`), `kwin/curtain` with `KVARTS_CURTAIN_DIR`, `early_graphics` in `scripts/kvarts-splash`, `kwin/unlock`, `packages/greeter/kvarts/DotScene.qml`.
The user found KWin's wobble clumsy and saw the right wall of a small window pass its left wall. KWin's wobbly windows and magic lamp are replaced by our own effects. The wobble is an exact solution of damped springs, and the whole displacement is scaled down so that its gradient stays under a limit: neighbours can come closer but never swap, at any window size and any strength. The magic lamp follows the Mac: the window bends into a neck first, then is poured into its taskbar icon; restoring is the exact reverse and can be interrupted.
A move that starts right after a resize must still not wobble when "wobble while moving" is off. The effect now does this itself, so the old trick of reloading the effect is gone.
The "Advanced" switch in Settings was removed: it hid only eleven fields and looked broken. Every setting is always shown.
A setting has one declaration; a page where people also look for it shows it by reference.
In the code: kwin/motion (jelly.h, genie.h, test.sh without KWin), kvarts-kwinfx loads kvartsjelly and kvartslamp, section property `also` in settings manifests.
The editor stays inside the wallpaper window: the desktop is scaled down beside a fixed panel. App windows of that monitor are minimised while editing and restored after, because the wallpaper window lies under them.
A widget over the edge or under the taskbar gets an extra mark and is counted from the whole screen; places without the mark are still counted from the free area, so old layouts do not move by a pixel.
The four layers are backdrop, behind the subject, subject, in front. X-ray shows the same four spread apart.
The capture source is never told a size: a probe takes width and height out of the caps answer before it reaches the source, and only our own scaler changes the picture. KWin 6.8 with PipeWire 1.6 gives a stream in any size its client asks for; the hardware encoder's limits ("160 and wider") travelled up the chain and became that request.
When a recorded window changes its shape, the file keeps its size and gets black borders.
In the code: `free_source` and `fix_size` in crates/kvarts-record-engine/src/pipeline.rs.
Only one of our effects may redirect a window. When a wobbling window is minimised, the wobble writes its grid into the window's data, lets go, and the lamp starts from that shape; the wobble does not take a window that the lamp holds.
The lamp ends at the panel's inner edge, since panels are translucent. A hidden panel reports the screen's edge instead of its icon.
In the code: kwin/motion/share.h, kvarts-jelly.cpp `release`, kvarts-lamp.cpp, genie.h, packages/panels/kvarts/Main.qml `report`.

## Tried and ruled out
- A cut size in pixels as its own theme value: the corner radius setting would have silently stopped working.
- Cutting the outer corners of program windows: KWin only rounds natively, and an own shader would cost games their direct output to the screen. Only surfaces Kvarts draws itself are cut.
- A mere rule for agents not to do it: one overlooked line costs the user all open work.
- A crash of the window manager or a reboot as the cause: no core dump, same boot, and the journal shows systemd being asked to exit 2 ms after the test's last output.
The cut corners and the frame plugin were suspected first; old and new versions behave the same. With the glide effect off the fault was gone.
- Starting the session locked before the password, warming up user services before it, and a blurred wallpaper behind the password field: the user refuses anything that weakens the login.
- Testing the handover in a virtual machine with BIOS firmware: its VGA console takes the screen back and the splash stays black. With UEFI it behaves like a real computer.
Limiting single grid points: it leaves creases. Stepping the springs once per frame: 60 Hz and 240 Hz felt different; the movement is now put in the middle of the step. Declaring a key on two pages: a test forbids it, and defaults would drift apart.
A new "show desktop" command: minimise and restore already existed, so no daemon change was needed.
Counting every place from the whole screen: it would have shifted all existing layouts.
Removing pixel-aspect-ratio from the answer as well: the next element then guesses 1/2147483647. It must stay 1/1.
Judging colours by a self-made KWin screenshot that ignores its `format` field: a nested session answers RGBA, the host BGRA, so red and blue looked swapped in recordings that were right.

## Watch out
- Test sessions running at the same time need different names, or they share one socket and delete each other's folders.

In the code: KVARTS_DEV_NAME=<name> scripts/kvarts-dev virtual <seconds>.
- Any own test launcher (dbus-run-session, bare kwin_wayland) must be started through the sandbox too.
- Services on the system bus (battery, network) are absent in a test unless it is opened on purpose.

In the code: KVARTS_SANDBOX_SYSTEM_BUS=1.
KWin reports no user resize for a program that sets its own size (Steam is believed to do so, not confirmed), so a terminal looks fine while Steam drifts. Test with a window that resizes itself in uneven steps. A drag that ends in a tile must still glide.
- In a Plymouth script a name first used inside a function is lost when the function ends. That is why typed password dots never showed. Create it globally first.
- The curtain plugin loads only into the KWin it was built for. After a KWin update the login screen starts from black until `kvarts-greeter apply` runs again.
- Checked frame by frame in a virtual machine only. NVIDIA, HDR and two monitors were not checked.
In a nested test session the effects of the user's kwinrc are loaded too: unload KWin's own magiclamp and wobblywindows, or two effects bend one window. Super + drag does nothing there; start a drag with workspace.slotWindowMove() / slotWindowResize() from a KWin script.
In a nested test, packages outside the home data directory are refused and a notification says so. That card is hidden from screenshots but still takes clicks, so buttons in the top right corner look dead. Put only the widgets into the test data directory.
The resize handle and the outline of a widget over the edge must be held to the visible desktop, or it cannot be made smaller again.
In the code: shell/kvarts/modules/widgetGrid.js (KEEP, anchored, sheet), Widgets.qml, WidgetEditor.qml, PackageHost.qml (trusted).
Synthetic test sources do not show this bug, since they do not scale. Test with the real daemon in a nested session and read the size of the file.
Nested test sessions read the user's own kwinrc. There the wobble may be on for resizing only, and a test that moves a window then proves nothing.
