---
title: "Widget lists and other-place time are shared elements, and the time zone is picked in its own search window"
author: Kvarts
date: 2026-12-16
branch: architecture
cost: { minutes: 17, tokens: 132127 }
id: l-73dd96bf
scope: repo
status: active
src: agent
touches:
  - docs/WIDGET-API.md
---

## Decided
- The user chose a shared list editor over code inside the widget options window, because widgets and parts of the panel can reuse it.
- The user chose a search window for picking a time zone over typing its name by hand.
- Time elsewhere is a shared element too. The command line tool reads the offsets from the system, because QML cannot: Qt 6.12 has no Intl and silently ignores a time zone option.
In the code: shell/qml/Kvarts/Controls/ListField.qml, ZoneButton.qml, shell/qml/Kvarts/TimeZones.qml and ZonePick.qml, shell/kvarts/modules/ZoneWindow.qml, `kvarts-ctl zones` (crates/kvarts-ctl/src/zones.rs).

## Tried and ruled out
- A list editor only in the options window: the next place would have to write it again.
- A text entry for zone names: less code, but the user picked the window.
- Checking the list kind with a different widget without time zones: not chosen.
