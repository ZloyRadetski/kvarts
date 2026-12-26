---
title: "Task Manager labels use their own translation context, because shared catalog strings like Memory were too long for table headers"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 7, tokens: 92811 }
id: l-e7e76fd5
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - crates/kvarts-taskmgr/Cargo.toml
  - crates/kvarts-taskmgr/build.rs
  - crates/kvarts-taskmgr/src/main.rs
  - crates/kvarts-taskmgr/src/procs.rs
  - crates/kvarts-taskmgr/ui/app.slint
  - docs/TASKMGR.md
  - i18n/ru.po
  - i18n/template.pot
  - session/install.sh
---

## Decided
Column and tab labels in the Task Manager that already exist elsewhere in the catalog ("Memory", "Details") are asked with a context ("task manager"), so they get their own short Russian text instead of the long one other screens use.

## Tried and ruled out
Plain `tr("Memory")`: the shared translation was "Оперативная память", which was cut off in a 100 px column. Widening the column would have squeezed the command line.

## Watch out
`kvarts-i18n update` adds only new strings: a string whose English text already exists elsewhere is silently reused with the old translation, so a reused word can look fine in the catalog and still not fit. Check the window after the first run in a non-English language.
The three failed builds were plain Slint rules: `ListView` needs `import ... from "std-widgets.slint"`, `Window.title` has no Rust setter (bind it to an own property), and a child in a layout cannot set `x`.

In the code: crates/kvarts-taskmgr/src/main.rs (`trc("task manager", ...)`), i18n/ru.po.
