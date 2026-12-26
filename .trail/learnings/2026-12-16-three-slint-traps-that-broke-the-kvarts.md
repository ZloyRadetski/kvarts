---
title: "Three Slint traps that broke the task manager layout: centred children, short graphs, window shrinking"
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-7b6a25fd
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-taskmgr/Cargo.toml
  - crates/kvarts-taskmgr/src/main.rs
  - crates/kvarts-taskmgr/src/perf.rs
  - crates/kvarts-taskmgr/ui/app.slint
  - docs/TASKMGR.md
  - i18n/ru.po
  - i18n/template.pot
  - crates/kvarts-taskmgr/src/nets.rs
  - crates/kvarts-settings/ui/app.slint
---

## Decided
In the Slint apps, give a divider line an explicit y, give stretched graph paths an explicit fill fit, and place rows that appear and disappear by hand instead of adding them to a vertical layout.
Check anything that asks a Kvarts daemon against the live session by running the ignored hardware test on the host, because the nested test compositor showed the network address as a dash although the daemon was running and answering.
Check keyboard and mouse handling in the Slint apps by replaying events into the real window (`window().dispatch_event`) from a temporary timer in the nested test compositor, because screenshots of a driven session showed that End with no selection jumped to the first row, which unit tests had accepted.
Suspend is refused for the compositor, the init system, D-Bus and the task manager itself, because a stopped one freezes the session with nothing left to resume it from.
A right-click or drop-down menu leaves the page behind it undimmed, because the user asked for the darkening to be removed; only real dialogs (properties, processor choice) darken the page.
The settings window has a large minimum size, about the size at which the user showed it, because they asked for it not to shrink below that. The cost is that it does not fit a screen about 768 pixels tall.

In the code: `crates/kvarts-taskmgr/ui/app.slint` (overlay 1 is the menu), `crates/kvarts-settings/ui/app.slint` (`min-width`, `min-height` of the window).

## Tried and ruled out
- A conditional horizontal row of repeated mini graphs inside the layout: the window dropped to its minimum size when the row appeared.

## Watch out
- A child rectangle with a height but no y is centred in its parent, so a "top border" runs through the middle of the text.
- A path keeps its viewbox proportions by default, so a wide graph stops short of the right edge.
- Only screenshots show these; the build and unit tests pass with all three.

In the code: crates/kvarts-taskmgr/ui/app.slint; screenshot with KVARTS_DEV_HOOK=<script> scripts/kvarts-dev virtual and `kvarts-taskmgr performance gpu`.
- In the nested test session the daemons are not reachable (no address, gateway or DNS there), so it is only good for judging looks; otherwise a working feature reads as broken.

In the code: `crates/kvarts-taskmgr/src/nets.rs` (`real_cards`), `scripts/kvarts-dev virtual`.
- A list that refreshes every second shifts after the keyboard scrolls to the last row: a process started by the test (the screenshot tool) pushes that row out of view, so it reads as a scroll bug although it is not.

In the code: `crates/kvarts-taskmgr/src/act.rs` (`may_suspend`, `step`), `crates/kvarts-taskmgr/ui/app.slint`.
