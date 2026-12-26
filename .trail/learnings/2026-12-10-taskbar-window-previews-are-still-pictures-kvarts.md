---
title: "Taskbar window previews are still pictures taken by the window service, not live video from Plasma's libraries"
author: Kvarts
date: 2026-12-10
branch: architecture
cost: { minutes: 14, tokens: 454054 }
id: l-f2c1cb4a
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
---

## Decided
- kvarts-wmd asks KWin's ScreenShot2.CaptureWindow for each hovered app's windows and refreshes once a second, because it needs no Plasma library and works in a VM without GPU.
- The hover card keeps itself open with a HoverHandler on the card (the parent of its tiles) plus one on the strip between icon and card. Both feed one timer that closes the card.

## Tried and ruled out
- Live thumbnails through KPipeWire: a new KDE dependency that the clean VM does not have.
- A HoverHandler on an empty item placed behind the card. In the VM the pointer on a tile counted as "left", so the card closed about 220 ms after the pointer reached it, and a window could not be closed with the middle button in time.

## Watch out
- KWin answers ScreenShot2 only to a program whose installed .desktop file (Exec = the exact binary path) lists it in X-KDE-DBUS-Restricted-Interfaces. In the nested dev session set KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 instead.
- A new cloud-image Arch has no commented ru_RU line in /etc/locale.gen: append the line, a sed uncomment silently does nothing.
- Hover UI can be screenshotted without a pointer: copy packages/ into a temp XDG_DATA_HOME and add a Timer that calls the component's hover function.

In the code: crates/kvarts-wmd/src/thumbs.rs, session/kvarts-wmd.desktop, shell/qml/Kvarts/Controls/TaskTip.qml, vm/seed/user-data.
- Qt delivers hover to a handler only through items that are ancestors of the item under the pointer. A sibling loses it to a MouseArea with hover enabled on top.
- Reproduce with the VM: pointer moves through QMP (vm/qmp.sock), then read the window list from kvarts-wmd's socket. Pauses between moves do not hide the bug, the hover target does.
- A quick restart of kvarts-shell in the VM also closed every app window started from the same session; the cause is not found yet.

In the code: shell/qml/Kvarts/Controls/TaskTip.qml (gapHover, cardHover, onCard, closeT).
