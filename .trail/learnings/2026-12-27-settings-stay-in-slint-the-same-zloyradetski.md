---
title: "Settings stay in Slint: the same page drawn in QML opened slower and took about three times the memory"
author: ZloyRadetski
date: 2026-12-27
branch: worktree-agent-a8e9f27e776c1222b
cost: { minutes: 16, tokens: 169517 }
id: l-445cadde
scope: repo
status: active
src: agent
touches:
  - docs/SETTINGS-QML.md
  - tests/look/settings-measure.py
  - tests/look/settings-measure.sh
  - tests/look/shoot.sh
  - docs/facet/components.md
  - shell/qml/Kvarts/Controls/PageHead.qml
  - shell/qml/Kvarts/Controls/SettingRow.qml
  - shell/qml/Kvarts/Controls/qmldir
  - shell/settings/shell.qml
---

## Decided
The trial of moving Settings to QML came out as "no go": warm start of its own QML process was about 2.5 times slower
to the first picture and used about 3 times the memory, while drawing less than the Slint page. The plan's rule is to
stay with Slint if clearly worse.

## Tried and ruled out
A QML window inside an already running shell process opens almost as fast as Slint, but about 90 MiB is not given back
after it closes.

## Watch out
Cold starts look equal only because both are dominated by building GPU caches. The hidden test session is often loaded
by other runs, so take several runs and report ranges.

In the code: docs/SETTINGS-QML.md (numbers), shell/settings/shell.qml (trial), tests/look/settings-measure.py.
