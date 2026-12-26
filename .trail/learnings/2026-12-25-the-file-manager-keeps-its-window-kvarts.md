---
title: "The file manager keeps its window memory in a state file, and hints, messages and table heads are shared parts"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 2, tokens: 18515 }
id: l-6657061a
scope: repo
status: active
replaces: l-27518028
src: agent
touches:
  - shell/kvarts/modules/FileManagerWindow.qml
  - packages/file-pickers/kvarts/RowView.qml
  - packages/file-pickers/kvarts/Strip.qml
---

## Decided
Column widths, the chosen columns, the side panel, saved searches and open tabs of the file manager are kept by the `FileMemory` singleton in one state file (`file-window.json` under the state directory), not through `Config.set`: they are the memory of a window, not settings, and settings keys must be described by manifests. A setting exists only for what a person chooses on purpose (`file_picker.one_click`, `file_picker.restore_tabs`, `file_picker.recent`).
Parts that other windows can use went to `Kvarts.Controls`: `Tip` (a hint with the shortcut), `Notice` (a message with Undo), `TableHead` (sortable, resizable columns).
Permanent deletion is in the file menu only while Shift is held, because it cannot be undone; the trash asks nothing, because `Notice` offers Undo.
`RowView.qml` drops columns by itself when the name would get less than 200 px, because a list without names is useless.
The path in `Strip.qml` is measured in the heavy weight of its last name; measured in the normal weight, the name of the open folder lost its middle.

## Tried and ruled out
A property named `left` in `Notice.qml`: Item already has a final one, the type does not load. An id equal to a property name (`count`, `tip`): the id wins and the binding silently reads the wrong object.
Typing Cyrillic with `TestEvent.keyClickChar` in a nested run: Quickshell aborts, it takes only ASCII.
