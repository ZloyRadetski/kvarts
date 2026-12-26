---
title: Panel parts never learned they were on a vertical bar because the host checked for an undefined bar property
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 8, tokens: 110907 }
id: l-edf72f12
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Controls/AppletHost.qml
---

## Decided
The panel hands a part its `bar` only if the part declares one. The check must be "the property exists", not "its value is not undefined".

## Tried and ruled out
Blaming the tray itself: its vertical layout was right, but it never received `bar`, so it laid its icons in a row and made the side bar's column wider than the bar.

## Watch out
`property var bar` with no default is undefined, so `item.bar !== undefined` was false for every shipped part and none of them got `bar` (slot, vertical, popup anchor). Only fixed-size parts looked fine on a side bar.
The nested dev session reads panel parts from ~/.local/share/kvarts/builtin, but the shell QML modules from the repo.

In the code: shell/qml/Kvarts/Controls/AppletHost.qml onLoaded; packages/panel-parts/*/Main.qml.
