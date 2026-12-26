---
title: Qt apps outside Plasma only get system colors through qt6ct
author: Kvarts
date: 2026-12-09
standing: true
id: l-89c714a4
scope: repo
status: active
src: init-sessions
---

## Decided
- Qt apps without Plasma ignore KDE colors, so Dolphin stayed light until the session set a platform theme and the palette was written for it.
- In the code: Session sets QT_QPA_PLATFORMTHEME=qt6ct (install qt6ct). `kvarts-look colors` writes ~/.config/qt6ct/qt6ct.conf, colors/Kvarts.conf and [UiSettings] in kdeglobals; GTK gets a marked block in ~/.config/gtk-{3,4}.0/gtk.css.

_From past Claude sessions here, Dec 9._
