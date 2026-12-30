# Shelf packages

`Main.qml`, usually a `PanelWindow` on the overlay layer (permission `shelf`). kvarts-filed keeps what lies on the
shelf, also over a reboot; the package draws `Shelf.items` and says how it is used:

`{id, kind: "file"|"image"|"text"|"link", path, text, name, pinned, own, missing, is_dir, size, icon, thumb}`

* `Shelf.view` is `{open, folded, near, x, y, output}`: draw only while `open`. `near: true` means it was called by a
  shake and `x`, `y` are the pointer on `output`; choose a place and tell it with `Shelf.place({open, folded, x, y, output})`,
  which is remembered.
* `Shelf.area` is set by the package: `{output, x, y, w, h}`, where a drop is taken now, `null` = nowhere. The Files window
  draws a drag itself while the pointer is in it; over this place it gives the drag to the system, so the shelf gets it.
* Taking in: a `DropArea` with `Shelf.takes(drag)` and `Shelf.addDrop(drop)`. Giving out: `FileArea` from
  `Kvarts.Controls`, then `Shelf.taken(ids)`; the user's setting decides whether they leave.
* `Shelf.act(ids, "open"|"reveal"|"copy"|"archive"|"edit"|"save")`, `Shelf.pin`, `Shelf.remove`, `Shelf.show(false)`.
* `WindowDrag` from `Kvarts.Controls` makes the card move, resize and close with the mouse bindings the user has for
  windows. Keep the window as large as the screen and still, with `mask: Region { item: card }`, and move the card.
* Give the window the namespace `utility`: KWin then leaves it out of screen shares.
