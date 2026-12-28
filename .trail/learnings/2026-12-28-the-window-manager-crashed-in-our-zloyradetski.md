---
title: The window manager crashed in our glass effect while a window was being closed
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 2, tokens: 57920 }
id: l-1c6beae7
scope: repo
status: active
src: agent
touches:
  - kwin/glass/kvarts-glass.cpp
---

## Decided
Nothing is fixed yet. The cause below is read from one crash stack and the code, not reproduced.
The glass effect listens for repaints of every window and asks the window for its surface in that handler. The repaint signal can still arrive while the window is being taken apart, and the cleanup for a deleted window does not drop this listener. The likely fix is to drop it there.

## Tried and ruled out
- Blaming the replaced plugin file: the crash dump marks it as deleted because an install had just written a new one, but the faulty handler is in the current source too.

## Watch out
An install replaces the plugin under a running window manager, so a later crash dump shows the old library as deleted and without function names.

In the code: kwin/glass/kvarts-glass.cpp, the Window::damaged connection in watch(), and forget(); crash stack: EffectWindow::surface() from ~WindowItem during ~X11Window.
