# Layout

## Start from the task

- Show what people came for first; fold rare things under a named row, in place.
- One group is one block with rows, not one card per row.
- The name comes first, then what it changes, with the value or control at the far edge. Text wraps; it is not cut off
  when the words matter.
- An action stands beside the thing it changes. A right click is a shortcut, never the only way.
- Extra width goes to more content or a second pane, not to stretched controls.

## A large window

```
┌───────────────┬──────────────────────────────────────────┐
│ name          │ path / of / the page          real facts │  service line, does not scroll
│ search        │ ▬▬▬╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷╷ │  ruler: how far the page is read
│ I   GROUP   3 │                                          │
│ II  GROUP   6 │ Title                          ┌      ┐  │
│   ├ page      │ What the page governs.          picture  │
│   ├▐page▌     │ SECTIONS 05   CHANGED 03       └      ┘  │
│   │ ● section │                                          │
│ III GROUP   9 │ Section ─────────────────────── 01 / 05  │
│               │ rows                                     │
└───────────────┴──────────────────────────────────────────┘
```

- The side column is `sheet`, the page `paper`. The column stays while pages change.
- A tree has at most three levels: group, page, section of the open page. The open page is always visible in it.
- The head of a page scrolls away with it; the service line stays.
- Counters are counted from the data, never written by hand.
- As the window narrows, drop the picture first, then the counters, then go from many columns of tiles to two. Settings
  must work at 900 × 600.

## A list and its detail

Show both while both stay readable. When room runs short show one, with a named way back, and keep the selection and
the focus. Align the heads of neighbouring panes and draw one line where they meet.

## A menu of the panel

- 8 px from the panel, no shadow. One shape for all: `PanelPopup`; a neck ties it to its button.
- **One picture, and it is the main thing itself** (`hero`): the level of the sound, the network around you, the charge.
  It is made of grain or a ruler, shows real data, and where it shows a quantity it can be dragged. It does not scroll away.
- Head: name and actions; the button at the right opens the full settings. Body: groups under small labels, with a count.
  Foot (`foot`): what is done to all of it, such as "Clear".
- **Its size does not change while it is open.** With `fit` it is as tall as its contents at the moment it opens; what does
  not fit scrolls.
- No crosses, busts or second script.

## A widget

- `WidgetCard` when it is clicked or typed in; otherwise text and scales may stand on the wallpaper.
- One fact is the largest. Everything else explains it and is at most half its size.
- It must read on a light and a dark wallpaper and at its smallest allowed size.
- Sizes, options and permissions come from the manifest: `docs/WIDGETS.md`.

## Dialogs

`Modal` in QML, `Ask` in Slint. A specific title, one sentence about what will happen, then Cancel and the verb. It
interrupts only for a decision. Long content scrolls while the title and the buttons stay in view.

## Keyboard

- Tab reaches every control; brackets show the focus, only for the keyboard.
- Escape closes the topmost thing and nothing else, then goes back one step at a time: the menu, the search text, the
  search, the window.
- Focus enters a dialog, stays in it, and returns to what opened it.
- A focused row is scrolled into view. Lists take the arrows, Home and End.

## Work only for what is seen

Nothing polls, samples or draws for a thing that is hidden. Build rarely opened parts when they are first opened. This is
the *speed* principle of the project, not a detail.
