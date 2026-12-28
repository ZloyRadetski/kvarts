---
title: "Alt+Tab can be looked at in the hidden test session, but only with its look file put in place and Alt held by one process"
author: ZloyRadetski
date: 2026-12-27
branch: architecture
cost: { minutes: 109, tokens: 1139775 }
id: l-be4f5340
scope: repo
status: active
src: agent
touches:
  - kwin/kit/Config.qml
  - tests/look/shoot.sh
  - docs/GLASS.md
  - docs/facet/liquid-glass.md
  - rices/liquid-glass/style.toml
  - i18n/ru.po
  - i18n/template.pot
  - crates/kvarts-config/src/style.rs
  - crates/kvarts-config/src/theme.rs
  - rices/liquid-glass/theme.toml
---

## Decided
The switcher is checked in the hidden session by calling KWin's shortcut over D-Bus while a fake keyboard holds Alt,
because KWin shows the picture only while the key is down. A rice's look reaches it only through the settings file that
the configuration daemon writes for KWin, because KWin's QML may not read other files.
The user found our Liquid Glass too dark and too flat and asked for the real library's shaders. The lens and body bending now follow kwin-effects-glass and the edge light follows liquid-glass-studio, because evenly dimmed glass looks like tinted plastic. Clear glass is toned by the light around each point, because white text must stay readable over white while a dark wallpaper should show through untouched. The user sets the clearness: 50 is the rice as made, and readability is promised only up to there.
In the code: the shared block in kwin/glass/kvarts-glass.cpp and shell/qml/Kvarts/Controls/glass.frag, `clearer` in crates/kvarts-config/src/style.rs, setting theme.transparency.
New layout options of a shared part (icons side by side, a clock in one line) are added beside the old anchors; the look check against the reference decides.

## Tried and ruled out
- Pressing Alt+Tab with the fake keyboard: the shortcut does not fire there, the windows stay as they were.
- Holding Alt from a process that ends at once: it fails because the key is let go with the process, so KWin switches
  without showing the picture.
- Judging the colours without the file: misleading, because the switcher then falls back to the standard look and it
  seems that the rice is broken.
- Loading the library itself as the effect: it assumes the glass is as large as the window and forces its own corner radius, so our separate plates cannot be drawn with it.
- Toning by the brightness of the single point: white text behind the glass turned flat grey, so the mean of the surroundings is used too.
- Copying the library's settings as numbers: its config is scaled inside, so the lens came out far too weak.
Replacing the anchors of the applet button and the clock with a Grid: it counts the gaps of empty columns and centres on half pixels, so every icon moved by up to 2 pixels.

## Watch out
The hidden session keeps the daemon's files in a runtime folder of its own name, and KWin reads the usual one, so the
file must be copied there first.

In the code: kwin/kit/Config.qml, scripts/kvarts-switcher, tests/look/shoot.sh (KVARTS_LOOK_HOOK); file kwin-look.ini;
busctl --user call org.kde.kglobalaccel /component/kwin org.kde.kglobalaccel.Component invokeShortcut s "Walk Through Windows".
- The surroundings must be sampled around the bent position, because otherwise a dark patch shows near the edge.
- Both shaders must change together, because a test compares the shared block.
A text inside a Grid needs an even height to land on whole pixels. The login and lock scene is plain QtQuick without our Theme and Style: leave it out of mass replacements, it breaks silently.
In the code: AppletButton.qml, Taskbar.qml, packages/greeter/kvarts/Scene.qml, tests/look/check.sh.
