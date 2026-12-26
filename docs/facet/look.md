# The look, in numbers

The names are those of `Theme` in QML; `kit.slint` has the same ones (`Pal`, `Size`, `Motion`), written `ink-bright`,
`r-tile`. The values show the default theme: check a picture with them, never copy them into code. A theme may change all
of them.

## Layers

Tone and a hairline make a layer. There are no shadows, gradients or blur behind our own surfaces.

| Layer | Token | Default |
|---|---|---|
| a hollow: a text field, the track of a slider | `well` | `#080808` |
| the window and its side column | `sheet` | `#0c0c0c` |
| the page, a menu, a card, a dialog | `paper` | `#111111` |
| a tile or a button at rest | `button` | `#191919` |
| under the pointer; the current or chosen thing | `raised` | `#242424` |
| a hairline | `line` | `#303030` |
| held down; a switch that is off | `plate` | `#3a3a3a` |

| Ink | Token | Default |
|---|---|---|
| titles, values, what is current | `inkBright` | `#f2f2f2` |
| ordinary text | `ink` | `#d8d8d8` |
| explanations | `dim` | `#a3a3a3` |
| numbers of rows, hints; never on `raised` | `faint` | `#828282` |
| the fill of what is on, of the main action | `accent` | `#f2f2f2` |
| the text of a danger or an error | `redBright` | `#f0574d` |
| the fill of the button that confirms a danger | `red` | `#e2342a` |

Text has a contrast of at least 4.5 : 1 with what lies under it.

The steps between the dark layers are small on purpose, so **the hairline carries the edge**. A side column and the page
beside it are still two different tones.

## The corner

One straight 45 degree face on all four corners, with a line as thick on the face as on the sides. `Cut` draws it.

| Shape | Token | Default |
|---|---|---:|
| page, menu, dialog | `radius` | 10 |
| tile, card | `rTile` | 8 |
| button, field, the row under the pointer | `rCtl` | 6 |
| tag | `rTag` | 5 |
| switch | `rToggle` | 3 |

The user chooses the size and also the shape: with `theme.shape.cut = 0` the same parts are round. So never draw a corner
yourself and never set a number: take `Surface` or `Cut` and a token. A cut is at most a third of the shorter side. The
only round thing is a small dot of state.

## Type

`Theme.fontUi` (Onest) for what is read, `Theme.fontMono` (IBM Plex Mono) for numbers, counters and service lines. Both
have Cyrillic; do not bring a font that lacks it.

| For | Token | px |
|---|---|---:|
| title of a page | `fHero` | 34, bold |
| title of a section | `fTitle` | 20, bold |
| a name in a large row, the search field | `fRow` | 15 |
| a row, an item | `fBody` | 13 |
| an explanation; data that is read (a size, a date, a type) | `fNote` | 12, `dim` |
| the label of a button | `fNote` | 12, semibold, ordinary letters |
| service labels, counters | `fLabel` | 11, mono, capitals, spacing `track` 1.4 |
| row numbers | `fMicro` | 10, mono |

All of them follow the text size the user chose (`text.scale`), so never write a size as a number.

## Space

`s1`–`s5`: 4, 8, 16, 24, 40. Heights: button or field `ctlH` 28, item of a menu `itemH` 32, row of a list `rowH` 44, head
of a menu `headH` 44.

## States: the same everywhere

| State | Look |
|---|---|
| at rest | `button` or nothing, with a `line` |
| under the pointer | `raised` |
| held down | `plate`, and `Press` shrinks it a little |
| **where I am**: the open page, the active window | `raised`, text `inkBright` |
| **what is chosen**: a tile, a theme | `raised`, a 2 px `inkBright` frame, a check mark |
| **on, or the main action** | filled with `accent`, dark text |
| keyboard focus | four brackets outside the part (`Corners`) |
| changed by the user | a dot before the name and a reset button |
| not available | 40 % opacity, and the reason in words beside it |
| dangerous | `redBright` text; a `red` fill only on the button that confirms |

## Yes or no

- [ ] In a grey, blurred copy of the picture you can still point at the side, the page and the controls.
- [ ] At most one main action in view is filled white; the other white things are switches that are on.
- [ ] What is chosen has a bright frame and a check mark, not a white fill.
- [ ] Every corner comes from the library and turns round when the user asks for round corners.
- [ ] No shadow, glow, gradient or blur was added.
- [ ] Every ornament says something true, or lies on empty background away from text.
- [ ] With the pointer away nothing moves and nothing is redrawn.
