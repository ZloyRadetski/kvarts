---
title: "The file manager draws files as things, remembers the look per folder and drops what a search hides from the selection"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 67, tokens: 1139670 }
id: l-1cba7618
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-record-engine/src/cuts.rs
  - crates/kvarts-record-engine/src/main.rs
  - crates/kvarts-record-engine/src/pipeline.rs
  - crates/kvarts-recordd/src/cli.rs
  - crates/kvarts-recordd/src/daemon.rs
  - crates/kvarts-recordd/src/engine.rs
  - crates/kvarts-recordd/src/main.rs
  - crates/kvarts-wmd/src/cast.rs
  - crates/kvarts-wmd/src/keys.rs
---

## Decided
The user approved a mockup first (docs/mockups/files.html), then the real code. Tiles show files as things (a folder with its own pictures, a sheet with the first lines), a list and columns stand beside them. "By content" is the default look: tiles where most files are pictures, a list elsewhere; a look chosen in a folder is kept for that folder. One click selects, two open. Proportions and first lines come from the file daemon for a whole folder at once, quick things first, so the view never reads files itself.
A walk along the columns stays in columns whatever was chosen in the folders on the way. What a search or the kind filter hides is not selected any more, so "to trash" cannot reach a file nobody sees.
In the code: packages/file-pickers/kvarts, FileBrowserModel.qml, FileViews.qml, crates/kvarts-filed/src/peek.rs, shared FolderShape, FileSheet, ShareBar.

## Tried and ruled out
Delaying the destruction of the second pane's model: the view still saw null, because the Binding writes the new value before its `when` turns false. The window keeps the last live model for the views instead.
Dragging a file that is not selected: a press there starts the choosing frame, as before, because rows take the whole width.

## Watch out
Words put into a laid out page once (heads of sections) stay in English if the translation is read later: lay the page again when I18n.data changes.
Catalogs of the system and the packages are merged and the system's wins: "Cut" came out as the corner shape. Use a context for short words.
The file window is drawn in software: no shaders.
