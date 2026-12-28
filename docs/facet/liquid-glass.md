# Liquid Glass: the second rice

The other pages of this folder describe **Facet**, the look of the rice `kvarts`. This page describes the rice
`rices/liquid-glass`. What it does not mention stays as in Facet: the scale of text and space, the words, and all of
[behavior.md](behavior.md), which holds for every rice.

**What of Facet does not hold here.** "No shadows, gradients or blur" and the cut corner are rules of the rice Kvarts.
Here the material is glass and corners are round. The other bans stay: no glow for ornament, no decoration that says nothing.

The drawing is our own: no pictures, icons, wallpapers or fonts of Apple.

## Where things are

| What | File |
|---|---|
| colours, corners, font | `theme.toml` |
| materials, buttons, sliders, switches | `style.toml` |
| settings it brings (accent from the wallpaper, spring) | `settings.toml` |
| taskbar, launcher, notifications, indicator, window frame | `packages/` |

Nothing outside that folder knows the name of this rice. If something cannot be said in `style.toml`, a key is added to
the style for all rices; there is no `if` for this one.

## Material

| Surface | Kind | Opacity of the tint |
|---|---|---|
| taskbar, menus, popups, notifications, cards | glass | almost none (0.06); the effect holds back what is bright under it |
| a tip | translucent | nearly dense: it is small, and read at once |
| a window and its frame | solid | 1 |

- **Text comes first.** White text keeps 4.5 : 1 over a white wallpaper; a test counts it. The glass is clear over what
  is dark and darkens only what is bright (`dim`), judging by the light around each point.
- **The user has the last word on clearness.** Settings, Colours, "Transparency of glass": 50 is the rice as made, less is
  denser, more is clearer. The contrast is promised up to 50; above it the user chose the picture over the text.
- **One layer of glass.** What lies on glass is drawn with light: a pale fill and a hairline. `Surface` sees to it.
- **The edge does the work.** The middle is calm and blurred, the bending is in the wide lens along the edge (`edge`, 26 to
  40 pixels) and in the light on it (`rim`).
- **It lies above the picture.** A soft shadow (`shadow`), deeper over bright things and coloured by them, and light from
  beside the plate on its edge (`spill`). A large plate is thicker than a small one (`depth`).
- **The taskbar goes with what is under it.** Over something bright its glass turns light and what lies on it dark, over
  something dark the other way round (`flip`). Menus stay as the theme has them: they are read, not glanced at.
- **A list has no hard end while there is more of it.** Its content melts away at that edge (`fade` in `[part.scroll]`);
  only the content, the glass under it stays.
- **It forms, it does not fade in.** The lens grows from flat; opacity hides only the first moment.
- **Without the effect it is still whole.** The surfaces turn dense, with the same corners and lines. Look at both.
- "Less transparency" makes everything solid.

## Shape

- Corners are continuous (`continuous = 1` in `theme.toml`): the curve leaves the straight side gently, further from
  the end than an arc would. A capsule and a circle stay what they are. The glass, its lens, its shadow and the fill and
  hairline of `Cut` follow one formula (`cornered`; a test keeps the copies equal, `kwin/glass/test.sh` checks it).
  Windows and their frames keep arcs.
- Large plates have large round corners; what lies inside has smaller ones, so that the curves run side by side.
- The taskbar is one round plate for each group of parts, with the wallpaper between them. No dividing lines.
- Buttons are capsules, the knob of a switch and of a slider is a lying capsule, the buttons of a window are round.

## Windows with settings

- One flat list of pages on a plate of its own, a coloured picture before each name, a gap between groups.
- Rows lie in cards; the head of a page is a card too, with its picture, its name and one sentence.
- No service lines, rulers, crosses or numbers. Saving comes up as a bar only when there is something to save.
- All of it is `part.section`, `part.nav`, `part.page` and `part.tint` in the style; the window has no code for this rice.

## Colour and type

- Cool greys. Colour comes from the wallpaper through the accent, and marks what is on.
- Red, gold and green keep their meaning whatever the wallpaper is.
- One family, Inter, for text and for numbers. No Latin mottoes, no numbers of sections as ornament.

## Movement

- Menus and plates arrive with a soft spring: one small overshoot, never two.
- **What is held turns into a drop.** The knob of a switch and of a slider is dense and white at rest; while it is pressed
  it swells into a clear lens, and the track is seen through it, larger and bent at the edge. The chosen part of a
  `Segmented` does the same on its way. Let go, it is dense again. A rice asks for it with `lens` in `[part.toggle]`,
  `[part.slider]` and `[part.tabs]`; Settings, GTK and Qt programs have the same shapes without the bending.
- **Glass answers a press.** Light comes up in the plate under the pointer, spreads, follows it while held and dies away;
  a plate beside it is lit on the side that faces the pointer. `glow` of the material; a rice without it has none. This is
  an answer to the hand, not an ornament.
- What is pressed swells by a few pixels and springs back, where elsewhere it shrinks (`swell` in `[part.press]`).
- "Reduce motion" takes the spring away; things then only fade. A button shrinks and the light does not spread.

## Yes or no

- [ ] Readable over a white, a black and a motley wallpaper, with the effect and without it.
- [ ] No glass on glass, except the lens of what is held; it is gone when the hand is.
- [ ] Windows are dense.
- [ ] Choosing the rice and going back leaves the standard look pixel for pixel:
      `KVARTS_LOOK_THROUGH=liquid-glass tests/look/check.sh`.
