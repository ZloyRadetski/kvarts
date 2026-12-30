---
title: "Glass on a window in the hand takes its values from the chosen look, and from Liquid Glass when the look has no glass"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 103, tokens: 1271520 }
id: l-b9207c58
scope: repo
status: active
replaces: l-0793fcd7
src: agent
touches:
  - kwin/glass/material.h
  - tests/look/pointer.py
  - tests/widgets/snap.qml
  - crates/kvarts-wmd/src/reopen.rs
  - i18n/ru.po
  - i18n/template.pot
  - kwin/curtain/kvarts-curtain.cpp
  - packages/greeter/kvarts/Scene.qml
  - scripts/kvarts-greeter
  - settings/71-animations.toml
---

## Decided
The user saw that the glass of a dragged or resized window was not the same liquid glass as the shell's: it shared the maths but had its own fixed values. It now takes the material of the look's menus, or of Liquid Glass's where those are not glass, so there is one set of values and one loader for both effects. The separate blur slider went away with it; "Transparency of glass" still counts. Dragging and resizing keep separate switches, so either works alone. Holding the glass towards the window's own brightness stayed, for the text.

In the code: `dragged` in `glass.json` written by configd, `kwin/glass/material.h`, `liquid_menu` in `style.rs`; `anim.drag_glass`, `anim.resize_glass`, `anim.drag_glass_colour`.
The user found that sticky edges did not let a widget be resized further. The hold was wider than a grid cell on both sides of every line, and lines of all other widgets count from any distance, so sizes near a line could not be chosen without the key that turns snapping off. A pulled edge now holds within less than half a cell; a moved widget keeps the wider hold.

In the code: `GRIP` and `PULL` in `widgetGrid.js`, `tests/widgets/snap.qml`.
Leaving the login screen has its own duration, shorter than unlocking: the user's session does not start before it has played, so every millisecond of it is added to login. The login entrance is short and a key press shows the password line at once. The login clock ticks by seconds, because a standing seconds display was taken for a hang.
In the code: anim.login_ms (settings/71-animations.toml, leave_ms in scripts/kvarts-greeter, default 240); hurry() in packages/greeter/kvarts/Scene.qml; SystemClock in shell/greeter/shell.qml. Changes reach the real login screen only after `kvarts-greeter apply`.
The host swaps the model under the same view objects when the tab changes. So anything a view builds by code from the model, and keeps (the laid-out rows, a text field), has to be built again when the model object itself is replaced, not only when the model reports that something changed.
Holding a carried file over a tab opens that tab (the user expects this, as in other file managers). The carried file is drawn by the program itself, so drop areas never hear of it: the shared "rest here and it opens" control was given a flag the program sets itself, so one delay covers both its own drag and a system one.
Settings keeps every change until Save is pressed; a flipped toggle alone applies nothing. To try one end to end in the hidden session, maximize the window, flip it, press Save, then read the session log for the command that would have run.

## Tried and ruled out
Starting a resize in the hidden test session by pressing on the window's corner just inside its frame: the resize did not start and the picture looked as if the glass were broken. Pressing one pixel outside the side edge works.
- Blaming the session services: in the journal of five boots the desktop was visible about 1.7 s after the password and the shell's QML loads in 0.25 to 0.35 s; a cache for it would gain little.
- A persistent cache directory for the login screen (0.2 to 0.3 s): not done, because cached code that survives a reboot would let a compromised greeter account stay.
- Password checking and typing as the cause: PAM plus teardown is about 0.1 s and the dot wave drops no frames on a virtual 60 Hz output.
Relying on the model's "the list changed" signal: a tab that was read earlier never sends it again, so the title and details followed the tab and the list stayed on the previous folder.
Only switching the tab: the other tab can have another view, rebuilding the view destroys the press that carries the file, so the view is changed after the drop. The system drag's carrier was moved out of the views for the same reason.
Flipping the toggle in the window as it opens and looking for the applied command: nothing is logged and nothing is saved, which reads as a broken setting. It is only that the bar with Save is below the screen's work area there.

## Watch out
A running KWin keeps the old plugin until the next login. While resizing, the buffers of the glass are made anew whenever the size changes; how smooth that is on large windows was not measured, nor were HDR, two screens and other scales.

In the code: `tests/look/pointer.py drag` with `KVARTS_LOOK_GLASS=1` and `KVARTS_LOOK_HOOK`.
A widget still cannot be made larger than the screen, which can feel like a wall with the full-width sound bar.
- On 2 of 5 boots the login screen hung 5 to 6 s with `nvidia-drm Flip event timeout on head 0/1` in the kernel log while its compositor started. Cause not known and not fixed.
- After a KWin or Qt update the first login rebuilds the plugins before the compositor starts (1.4 to 6 s each, in parallel); this shows as a long black screen.
A new view package, or new kept state in this one, needs the same handling.

In the code: `onPickerChanged` in packages/file-pickers/kvarts/FileScroll.qml and Strip.qml; the swap is the `Binding` on `picker` in shell/kvarts/modules/FileManagerWindow.qml.
The pointer places of the carried file are those of one window and every window of the process reads them, so anything reacting to them must first ask whether the drag is its own. The sidebar still does not ask. A file taken past the window edge goes on as a system drag and is copied, not moved.

In the code: `held` in shell/qml/Kvarts/Controls/DragHover.qml; `carrying` and `paneDrop` in shell/kvarts/modules/FileManagerWindow.qml; `viewShown` in packages/file-pickers/kvarts/Main.qml.
The hidden screen is small. A person with a screen about 900 px high would most likely lose the Save bar behind the taskbar too; not checked on a real one.

In the code: save/revert bar in crates/kvarts-settings/ui/app.slint; `stage` and `save` in crates/kvarts-settings/src/main.rs; the log line starts "kvarts-configd: apply <key>".
