# The language

[look.md](look.md) has the numbers. This page has the reasons and the words.

## Principles

1. **A printed sheet, not app chrome.** Large windows read like a sheet of a drawing: a service line on top, a ruler under
   it, a large title, numbered sections, hairlines instead of boxes.
2. **Everything listed has a number.** Groups in Settings carry Roman numerals (`III`), pages a place (`III.2`), sections
   a count (`01 / 05`). Numbers are mono. A place in a sequence has a leading zero; a plain count of things ("7 files")
   has none. The user's own things (files, folders, tabs) are not numbered: they have names.
3. **A ruler shows a position**: how far a page is read, how loud, how much of a track has played. It is never a pattern.
4. **Lines before boxes.** Separate with space first, then a hairline, then a change of tone. Do not put a card in a card.
5. **Quiet first, one white.** Almost every button is quiet. White is spent on what is on and on one main action.
6. **A change applies when it is made.** No "Save" for ordinary settings; a changed value can be reset. Something that can
   leave the user without a picture, a network or a login asks first, or returns by itself.
7. **No invented data.** A counter counts, a graph shows real samples, a caption names a real source. No barcodes, fake
   serial numbers or telemetry.
8. **Density depends on the place.** The full set of ornaments belongs to Settings and other large windows. A menu of the
   panel has the shape, lines, labels, digits and one working picture in grain. A widget lives on a wallpaper and has fewer still.
9. **One picture per screen.** In large windows it is a bust from antiquity made of dots (`Halftone`) with its source in
   the caption. In a menu of the panel it is the thing the menu is about, and it can be used.
10. **Still at rest.** Motion answers the hand or a change of state, then stops.
11. **The user has the last word.** Colours, fonts, corner shape and size, animation speed come from the theme and the
    settings. A part that ignores them is broken.

## The second script

Ryoku sets a second script beside its names. **Kvarts never does: no Chinese or Japanese characters anywhere** in the
interface, in pictures of it or in examples. Our counterpart is a short, real Latin word (`FORMA`, `SONVS`) beside the name
of a group or the picture of a page, small and faint, in Settings only. A theme can switch it off (`theme.shape.latin = 0`), so nothing may depend
on it. Large ornamental numbers are Roman.

(Text the user typed, names of files or tracks, and the names of languages are content, not ornament: show them as
they are.)

## Words

Use these in code, comments and reviews.

| Word | What it is | Part |
|---|---|---|
| **sheet** | the window as a printed page | `Theme.sheet` |
| **plane** | a surface with a tone and a corner | `Surface`, `Cut` |
| **service line** | the mono line at the edge of a window: the path at the left, facts at the right | `MetaStrip` |
| **ruler** | ticks with a mark | `TickRuler` |
| **section head** | a name, a hairline to the edge, a count or an action | `SectionHead` |
| **label** | the small head in capitals of a menu | `SectionLabel` |
| **tree** | numbered groups, pages and sections with lines | `Tree`, in Slint `TreeGroup`, `TreePage`, `TreeSection` |
| **tile** | one of several things chosen by its looks | `Tile` |
| **tag** | a word in a small frame | `Tag` |
| **brackets** | four corner marks: focus, a picture, a chosen area | `Corners` |
| **crosses** | the sparse grid on empty background | `CrossGrid` |
| **dot picture** | a picture of dots with a caption | `Halftone` |
| **grain** | cells of one grid whose size is the value: a level, a charge, a cover | `Grain`, `GrainDigits`, `GrainSlider` |
| **neck** | what ties an open menu to its button | `MenuNeck` |
| **well** | a hollow one types into or drags in | `Field`, `LevelSlider` |

## Emphasis

Order in a view, from strong to faint: the title, the one main action, what is on, what is chosen, ordinary text,
explanations, numbers. If two things compete, make one quieter; do not make the other louder.

Colour is not a decoration here. Red means danger or failure and always comes with words. Pictures, covers and icons of
programs bring their own colours; the frame around them stays grey.

## Do

- Take the ready part first ([components.md](components.md)), a token second, a value of your own never.
- Check with a light theme, the round corners and the Russian text, which is longer.
- Give every button that has only an icon a name or a hint.
- Cover the corners of a picture with `Picture` (QML) or `Cropped` (Slint): `clip` cuts only rectangles.

## Do not

- Set `radius: 12`, a colour or a font size by hand.
- Mark a chosen row with a vertical bar at its left, or light the top edge of a plane.
- Put ornament behind or beside text in a small menu.
- Type capitals into a string: the font setting makes them ([copy.md](copy.md)).
- Offer a private picker of colours, fonts or styles: the shared buttons open the one window of the system.
