---
title: "The taskbar editor draws in a window of its own over the panel, because resizing the panel's window made its opening jump"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 9, tokens: 142242 }
id: l-5bde332a
scope: repo
status: active
replaces: l-7ae5096f
src: agent
touches:
  - shell/qml/Kvarts/Controls/BarEditor.qml
  - packages/panels/kvarts/Main.qml
---

## Decided
The parts of the panel are dragged on the bar itself, with a card beside it for adding parts and for hiding programs and tray icons; the user found a list in Settings inconvenient. The editor is a shared control, so another panel can use it. It has a transparent window of its own over the whole screen, and that one window takes the pointer over the bar and the card, so a drag never crosses windows. The panel's own window must not change size at all: the user called the first version, where it grew, very crooked. One value going 0 to 1 and back drives everything that opens on the bar, and the entrance starts only after the new window has drawn a frame.
Programs hidden from the taskbar still appear while they ask for attention; a tray icon set to "never" does not.

## Tried and ruled out
Growing the panel's window for the card: the resize and the entrance fell on the same frames, and closing removed the card at once.
Layer names for the editor's window: "utility" is kept out of screenshots by our window script (the card was missing from test frames though it was on screen), "dock" is a bar for the snow effect, an unknown name is animated by the window manager like an ordinary window. "on-screen-display" has none of this, only a short fade.
Drag tests that start a new fake-pointer client for every step: when the client exits with the button held, the release never arrives. One client fed through a pipe works.

## Watch out
The spare height of the panel's window comes from the icon magnification setting. Counting it from the current magnification, which editing takes to 0, resized the window and made the bar dip.
The order changes only after the dropped part has slid into its place, otherwise the row jumps. The settings echo back an older order for a moment after a change, so it is ignored for 600 ms.
A field in a per-monitor settings section becomes per-monitor itself; buttons are not allowed there.
The log of a test session loses its last few kilobytes: print padding before trusting that an event did not happen.
In the code: shell/qml/Kvarts/Controls/BarEditor.qml (overlay, grow, ready), packages/panels/kvarts/Main.qml (magnifySet, bleed, glide), kwin/scripts/kvarts-wm (isNote), kwin/snow (isBar).
