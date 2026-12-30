# Motion

Motion answers one of three questions: did that press land, what changed, where did this come from. If the answer is the
same without it, leave the thing still.

## Speeds

Three, from `Anim` in QML and `Motion` in Slint. The user can scale them or switch them off, and then they are 0.

| Name | ms | For |
|---|---:|---|
| `Anim.fast` | 90 | pointer over, press |
| `Anim.appear` | 170 | something shows up or goes |
| `Anim.change` | 210 | contents change, a frame glides to another choice, something unfolds |

```qml
Behavior on color { ColorAnimation { duration: Anim.fast } }
```

- Another built-in duration goes through `Anim.ms(…)`, never a bare number.
- Windows, menus and notifications that appear use the user's chosen animation package: `Fx`, `Anim.dur(event)`,
  `Anim.curve(event)`. Do not write a private entrance.
- `Press` inside a button gives the tactile shrink. Do not write another.

## What moves and what stays

| Cause | Moves | Stays |
|---|---|---|
| pointer over | the tone of the part | its size, text and hit area |
| press | `Press` | the neighbours |
| another choice | the frame glides to it; the choice counts at once | the labels in the row |
| another page | the page | the column, the service line |
| unfolding | the rows below the opener | the opener itself |
| a menu | the menu, from the edge it hangs on | the page under it |
| a picture in grain | it grows in once when its menu opens, from one side | the words around it |
| dragging a level | the value, at once | everything else: never put a spring behind the pointer |

- Colour and opacity never overshoot.
- New input starts from where the thing is now. Nothing queues or replays.
- Animate opacity and transforms. Change heights only for a small unfolding part: layout on every frame is slow.
- A thing whose picture moves keeps its hit area, or a pointer at its edge makes it flicker.

## The highlight that runs

From one button to its neighbour the highlight does not jump, it runs: a see-through drop of light leaves the last
control, stretches, and melts into the look of the one the pointer has reached. With the keyboard the four focus
brackets fly to the new control. Switched off by `anim.flow`, “less motion” or animations off.

The button keeps its own look under the pointer: the drop only shows the way. It runs between neighbours (a gap of up to
`s5`); from farther away, or after the pointer has rested elsewhere, nothing runs.

- QML: `Glide { on: ma.containsMouse; radius: root.radius }` inside the button. The shared buttons and rows have it, and
  `Corners` fly by themselves.
- Slint: `Flows { on: ta.has-hover; size: root.cut; }` inside the button; the window's last child is `Hints { }`, which
  draws the way and the flying brackets (`Press` tells it where the focus is).
- A new target on the way: the drop goes on from where it is drawn now, not from the last button, and it follows a
  control that is scrolled. Both edges move with `OutCubic`, in both toolkits.
- A list in a popup window, which the window's layer cannot reach, puts a `Runner` under its rows: one plate that runs
  from row to row.
- A Slint menu is a `MenuSheet`: it unrolls from its top edge, row after row, by Settings → Animations → menus. QML menus
  appear through `Fx`.

A new hand-made button takes `Glide` or `Flows` with it. The same pair lives twice, as `Segmented` does; a change to
one goes to the other.

## The switch: how `Segmented` moves

The model for every "one of a few". `Segmented` is made this way twice, in `kit.slint` (Settings) and in
`Kvarts.Controls` (widgets, panels, tools); a change to one goes to the other.

1. **The plate lies above the row, not under it.** It is opaque, `Theme.raised` with a 2 px line of `Theme.accent`, and
   covers the words it passes.
2. **It carries its own copy of the chosen word**, bright and weight 600. The words in the row never change weight or
   colour because of the choice, so nothing blinks or jumps while the plate is on its way.
3. **The word changes at once, the plate follows.** The choice counts on release; the plate takes `Anim.change` with
   `OutCubic` in `x` and `width`: it leaves fast and lands softly, without overshoot.
4. **A second click on the way** turns the plate from where it is. It does not finish the first trip.
5. **The first place is taken without a glide.** The plate starts to glide 80 ms after it is first seen, when the row
   has its final layout; otherwise it would fly in from the left edge on every opening.
6. **The pressed part shrinks** (`Press`, 0.95), a part under the pointer gets a `Theme.raised` ground and a bright word,
   both in `Anim.fast`.

**A plate one can see through** (`[part.tabs] lens = true`, as in Liquid Glass) cannot cover the words, they would show
double. There the plate is a window onto a second, bright row of the same words, and the ordinary words are drawn only
beside it: every word is seen once, and lights up as the plate passes. On its way the plate stretches like a drop, the
front edge arrives first, and a `Lens` lies on it; at rest there is no lens. Rules 3 to 6 hold as they are.

In QML the plate alone is `SlidePlate`: give it `host` and `item`, and it goes to that item. Put the words in it as
children if it lies above the parts. Leave them out if it lies under them, as in the session menu, where the tiles
carry large icons. `drop: true` gives it the stretch.

## Waiting

Nothing for the first moment; then a word that names the work; `ProgressBar` when the progress is known. The animation
ends with the work.

## At rest

**An idle desktop draws no frames.** No breathing, scanning, drifting or blinking ornament. What may tick is data
that is on screen: a clock, a graph of samples, a playing track; it stops when hidden. A clock without seconds wakes once
a minute.

With animations off every change is instant and nothing is lost: the same layout, words and order.
