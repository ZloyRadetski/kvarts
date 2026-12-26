---
title: "The taskbar takes clicks only on its visible bar, not in the room its magnified icons rise into"
author: Kvarts
date: 2026-12-26
branch: architecture
cost: { minutes: 6, tokens: 71438 }
id: l-26fa05ed
scope: repo
status: active
src: agent
touches:
  - packages/panels/kvarts/Main.qml
---

## Decided
The bar's input area is the visible bar alone. The room above it for magnified icons used to listen too, so that icons
grew as the pointer came near; when the bar stretched under a maximised window, that invisible strip covered the lowest
buttons of the window (29 px with the user's magnification of 0.5). The user reported a button they could not press.
Magnification now starts when the pointer enters the bar, and a click on the tip of a magnified icon goes to the window below.

In the code: `mask` in packages/panels/kvarts/Main.qml; the `prox` item and its hover handler are gone, `bleed` stays for drawing.

## Tried and ruled out
Dropping the strip only while a window touches the bar: not chosen, windows that end just above the bar would still lose clicks.

## Watch out
Anything put back into the mask above the bar takes clicks from windows. Measured on the live session with a maximised
test window: before, presses stopped 29 px from its bottom; after, hovering reaches 2 px.
A test that moves the real pointer fights with the user's mouse: measure by hovering, never click without knowing the
pointer is still inside the test window. Autohide and the look of the magnification were not checked by eye.
