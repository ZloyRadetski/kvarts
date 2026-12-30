# Parts

`import Kvarts.Controls`. Take the ready part before you draw one. The comment at the top of each file in
`shell/qml/Kvarts/Controls/` has an example; `shell/showcase` shows most of them in every state.

General rules:

- **The part asks, the owner decides.** `toggled(on)`, `moved(v)`, `picked(id)` ask for a change; set `checked`, `value` or
  `current` yourself. So the screen shows what the system says, not what was clicked.
- Give rows a `width`; heights come from the part.
- A part inside a plane has a smaller corner than the plane. The tokens already do this: `radius`, `rTile`, `rCtl`, `rTag`.
- Rows and items of a list do not have frames of their own; hairlines or space separate them.
- Whatever is clicked is reached by Tab, pressed by Enter or Space and has a name a screen reader says: take `HitArea`, never
  a bare `MouseArea`. An icon-only button has a hint.

## Surfaces and structure

| Part | For | Properties and signals |
|---|---|---|
| `Surface` | the base of everything visible: a plane with a hairline and the theme's corners | `color`, `radius` |
| `Cut` | only the shape: fill, line, size, which corners | `fill`, `line`, `lineWidth`, `size`, `corners`, `others`, `hole`, `lineFrom`, `lineTo` (a part of the line, for time left or work done) |
| `WidgetCard` | the plane under a desktop widget, with a head | `title`, `note`, `noteColor` |
| `Modal` | a question inside a window | `open`, `title`, `cardWidth`, `body`, `buttons`, `safe` (the button that has the keyboard on opening: the harmless one), `dismissed()` |
| `SectionHead` | head of a section: large name, hairline, count or action | `title`, and all of `SectionLabel` |
| `SectionLabel` | small head in capitals, for menus; `action` is reached by Tab | `text`, `note`, `noteColor`, `action`, `actionOn`, `big`, `acted()` |
| `MetaStrip` | the service line of a large window | `path`, `facts`, `lined`, `lineTop`, `walked()` |
| `Tree` | numbered tree with lines | `items`, `current`, `opened`, `picked()` |
| `Tag` | a word in a small frame | `text`, `on`, `danger` |
| `KeyCaps` | a keyboard shortcut drawn as keys, "Meta" as Super; `words()` gives the names on the caps | `keys` ("Meta+Shift+S", "Meta+LMB"), `bright`, `words(keys)` |
| `Glide` | the highlight that runs to this control from its neighbour under the pointer (see [motion.md](motion.md)) | `on`, `radius`, `reach` |
| `Corners` | four brackets: focus, picture, chosen area | `shown`, `gap`, `arm`, `thick`, `color` |
| `EdgeFloat` | a small plate over everything that the user drags to any edge of the screen | `screen`, `shown`, `edge`, `at`, `room`, `delegate`, `placed(edge, at)` |
| `CrossGrid` | crosses on empty background, large windows only | `cell`, `arm`, `color` |
| `Calendar` | a month; with `picks` its days can be chosen, by the arrow keys too | `month`, `today`, `dayHeight`, `picks`, `picked`, `chose(date)`, `turned()` |
| `CalendarMenu` | the menu under the clock: the day in grain, a ruler of the year, a month | `today`, `day`, `show(date)` |

### How a rice reaches the parts

A control draws its plate by the style of the rice (`docs/RICE-GUIDE.md`). A new shared control does the same, with these
parts and not with a plate of its own:

| Part | For | Properties and signals |
|---|---|---|
| `GlassPlate` | the plate of a floating surface when the rice asks for glass | see the file |
| `GlassOver` | glass inside a window that paints its own picture; `GlassPlate` makes it by itself | `art`, `matter`, `radius` |
| `GlassTone` | the colours of a window whose glass turns light or dark with what is behind; in a part of a panel: `Glass.ink(bar, colour)` | `scope`, `screen`, `light`, `of(colour)` |
| `Skin` | the picture a rice gave for the plate of a part | `look`, `drawn` (leave the own plate out) |
| `PartCode` | the QML a rice gave for one part; pointer, keys and speech stay with the control | `code`, `api`, `drawn` |

## Actions and choices

| Part | For | Properties and signals |
|---|---|---|
| `TextButton` | button; `sign`: an icon before the words; `on` is the main action or switched on, `chosen` the current one of several | `text`, `on`, `chosen`, `quiet`, `asWritten`, `labelFont`, `lit`, `tip`, `shortcut`, `clicked()` |
| `GlyphButton` | a `TextButton` that shows a glyph instead of words (undo, remove, move up); with `quiet` it has no plate until the pointer is on it (back, close, more). It always has a `tip`: what it does, with the shortcut | `icon`, and everything `TextButton` has |
| `Tile` | one of several, chosen by its looks; the sample goes inside | `title`, `note`, `chosen`, `sample`, `lines` (how many the name may take), `bare` (the sample has no frame of its own), `clicked()` |
| `Segmented` | one of a few, all visible; an option may be a word, a glyph or both; how it moves: [motion.md](motion.md) | `options` (`id`, `text`, `icon`, `tip`, `shortcut`), `current`, `name` (spoken), `picked()` |
| `ChoiceRow` | one of a list too long for Segmented | `text`, `options`, `current`, `opened`, `picked()` |
| `ThumbDrag` | a `MouseArea` for a thing that is clicked or pulled sideways (`Toggle`, `Segmented`) | `along`, `dragging`, `from`, `to`, `tapped()`, `pulled()`, `dropped()`, `settled()` |
| `Toggle` | the bare switch; clicked, or its knob pulled across | `checked`, `name`, `description` (spoken), `framed` (a frame when off), `toggled()` |
| `SwitchRow` | a named setting that is on or off | `text`, `sub`, `icon`, `checked`, `toggled()` |
| `ExpandRow` | a row that opens into its details | `title`, `sub`, `action`, `actionAlways`, `opened`, `current`, `lead`, `details`, `act()`, `expand()` |
| `Field` | a line of text | `text`, `name`, `echoMode`, `placeholder`, `icon`, `clearable`, `accepted()`, `edited()` |
| `ListField` | a list the user adds to, removes from and reorders; a removed entry can be taken back | `value`, `item`, `what`, `title`, `max`, `edited()` |
| `HitArea` | the clicked part of a thing of your own: keys, name, focus brackets, at least 20 px (usual 28); draws nothing else | `name`, `description`, `role`, `checkable`, `checked`, `tip`, `shortcut`, `tabFocus`, `acceptedButtons`, `wheels`, `pointing`, `ring`, `gap`, `least`, `hovered`, `pressed`, `clicked(mouse)`, `middleClicked(mouse)`, `rightClicked(mouse)`, `wheel(event)`; `mouse` is null from the keyboard |
| `Press` | the tactile shrink, put inside a button of your own | `target`, `down`, `amount` |

## Pickers, each opens the one window of the system

| Part | For | Properties and signals |
|---|---|---|
| `ColorButton` | a colour | `value`, `fallback`, `alpha`, `palette`, `title`, `tag`, `previewed()`, `picked()`, `canceled()` |
| `FontButton` | a font | `value`, `fallback`, `title`, `tag`, `previewed()`, `picked()`, `canceled()` |
| `FileButton` | a file or a folder | `value`, `what`, `mode`, `multiple`, `filters`, `title`, `currentName`, `placeholder`, `tag`, `picked()`, `pickedMany()` |
| `AppButton` | an installed program | `value`, `title`, `maxWidth`, `placeholder`, `tag`, `picked()`, `canceled()` |
| `IconButton` | an icon. It **picks** an icon; it is not a button that shows one | `value`, `fallback`, `title`, `tag`, `previewed()`, `picked()`, `canceled()` |

## Levels, progress, pictures

| Part | For | Properties and signals |
|---|---|---|
| `LevelSlider` | a level 0..1 on a ruler | `value`, `step`, `dim`, `name` (spoken), `face` (another look on the same behaviour, see below), `vertical`, `dragging`, `shown`, `moved()`, `released()`, `canceled()` |
| `LevelRow` | the same with a name, value and icon | `text`, `icon`, `fallback`, `app`, `value`, `step`, `dim`, `face`, `iconClicks`, `iconName` (what the icon button is called), `label`, `big`, `moved()`, `released()`, `canceled()`, `iconClicked()` |
| `TickRuler` | a ruler with a mark, only shows | `value`, `from`, `vertical`, `marked`, `lively`, `gap`, `major`, `tick`, `color`, `track`, `markColor` |
| `ProgressBar` | known or unknown progress | `value`, `indeterminate` (stands still with animations off), `paused`, `barHeight`, `name` (spoken) |
| `ShareBar` | what something is made of: parts as long as their shares, one can be chosen | `parts`, `current`, `least`, `slim`, `picked(id)` |
| `SpeedGraph` | a graph of live samples | `samples`, `maxPoints`, `limit`, `paused`, `speedLabel`, `lineColor`, `bare` (no frame and no words: a small one beside a figure) |
| `Figure` | digits that fill their box | `text`, `sample`, `color`, `family`, `weight`, `align` |
| `Picture` | a picture with the theme's corners | `source`, `sourceSize`, `status`, `whole`, `disc`, `turn`, `radius` |
| `Knob` | what is held and moved: dense at rest, a drop of glass while held if the style wants it | `color`, `radius`, `lens`, `held`, `over` (the track), `swell` |
| `Lens` | a drop of clear glass over a part of the same window | `over` (must not contain the lens), `radius`, `force` (0 changes nothing), `zoom`, `edge`, `light`, `follow` |
| `FolderShape` | a folder as a thing, its pictures look out of the pocket | `pictures`, `count`, `lit`, `tint` |
| `FileSheet` | a file without a picture: a sheet with its first lines and extension | `ext`, `kind`, `lines` |
| `Halftone` | a picture of dots with a caption | `source`, `caption`, `color`, `framed` |
| `CellGrid` | many small squares, each a day or an item | `count`, `columns`, `levels`, `mark`, `gap`, `interactive`, `name`, `cellName(i)`, `cursor`, `clicked(index)` |
| `Icon` | an icon of the theme in our colour | `name`, `fallback`, `color`, `size`, `weight` |

## Grain

Cells on one grid, small where little is said and full where much is. They are diamonds, and dots when the corners of the
theme are round. All of it is drawn by one shader, so a picture costs one rectangle; it grows in once and then stands still.
Grain always shows a real value: a level, a charge, a sound, a picture.

| Part | For | Properties and signals |
|---|---|---|
| `Grain` | any picture of cells | `cols`, `rows`, `grain`, `cell(x, y, w, h)`: what stands in a cell, or `null` for nothing, `of` (what the cells depend on), `level`, `color`, `endColor`, `offColor`, `arrives`, `play()` |
| `GrainDigits` | a large number | `text`, `dot`, `fine`, `replays` |
| `GrainSlider` | a `LevelSlider` drawn in grain: the picture itself is dragged | everything `LevelSlider` has, and `grain`, `cell`, `of`, `color`, `endColor`, `offColor`, `arrives` |
| `GrainLevel` | a row with such a level | as `LevelRow`, and `named`, `endColor` |
| `GrainCover` | a picture in grain; its lower edge may show the sound | `source`, `grain`, `bands`, `beat`, `color` |
| `GrainDevice` | a device that is as full as its battery | `kind`, `charge`, `on` |
| `MarkedScale` | a ruler that is lit up to the value | `value`, `steps`, `major`, `marked`, `color`, `track` |

The picture only draws; `LevelSlider` under it keeps the pointer, the wheel, the keys and what a screen reader says. For a
picture of your own give `LevelSlider` a `face`:

```qml
GrainSlider {
    value: Audio.volume; name: I18n.tr("Volume"); onMoved: v => Audio.setVolume(v)
    cell: (x, y, w, h) => y > h * (1 - x / w) ? [5, 1.5, x / w] : null      // a slope
}
```

## Menus and hints

| Part | For | Properties and signals |
|---|---|---|
| `PanelPopup` | the menu of a part of the panel | `item`, `bar`, `title`, `content`, `actions`, `hero`, `foot`, `menuWidth`, `menuHeight`, `fit` (as tall as its contents when it opens, up to `most`), `open`, `closedAt` |
| `MenuNeck` | the shape that ties an open menu to its button; `PanelPopup` has it already | `pane`, `edge`, `gap`, `middle`, `wide` |
| `MenuPane` | its head, its picture that does not scroll, its scrolling body and its foot | `title`, `content`, `actions`, `hero`, `foot`, `live`, `wanted()`, `play()` |
| `MenuRow` | a row of it | `text`, `sub`, `trail`, `current`, `danger`, `indent`, `checkable`, `checked`, `radio`, `branch`, `hovered`, `fg`, `lead`, `clicked()`, `pointed()` |
| `MenuNote` | what it says when empty | `text`, `icon` |
| `ScrollFade` | beside a `Flickable`: what goes on past an edge melts there instead of being cut, if the style says (`fade` of `[part.scroll]`); `reveal` scrolls a row clear of it | `of`, `scrolls`, `size`, `on`, `reveal(y, height, room)` |
| `ScrollMark` | beside a `Flickable`: a thin bar while there is more than fits | `of` |
| `PopupMenu` | a right-click menu inside a window | `open`, `anchorX`, `anchorY`, `anchorHeight`, `items`, `menuWidth`, `subMenuWidth`, `maxWidth`, `levels`, `focused`, `stripAt`, `waiting`, `up`, `closed()`, `unfolding()` |
| `ContextMenu` | a right-click menu of a thing on the panel; keys as in `PopupMenu`. A row may be words only (`note`, `strong`), keep the menu open (`stay`: a question asked in place) or take the keyboard (`focus`) | `item`, `bar`, `rows`, `handle`, `menuWidth`, `shownRows`, `unfolded`, `open`, `closedAt`, `cardHeight`, `itemAt` |
| `Tip` | the hint of a button inside a window: what it does and its shortcut. `TextButton`, `GlyphButton` and `Segmented` have one already | `item`, `text`, `shortcut`, `hovered`, `delay`, `show()`, `dismiss()` |
| `Notice` | what was just done, with the way back; it goes by itself | `say(words, action, keys)`, `dismiss()`, `open`, `stay`, `acted()` |
| `TableHead` | the titles of a table: sorting, widths, a menu of columns | `columns`, `sort`, `descending`, `gap`, `places`, `at(id)`, `sorted(id)`, `resized(id, width)`, `settled()`, `menuRequested(x, y)` |
| `BarTip` | the hint of a thing on the panel | `item`, `bar`, `title`, `sub`, `danger`, `hovered`, `delay`, `open` |

`Surface` also answers to the names of a `Rectangle` (`border.color`, `border.width`).

Beside these there are parts for applets of the panel (`BarMenu`, `BarEditor`, `AppletButton`, `AppletHost`, `TrayItem`, `TaskMenu`,
`TaskTip`; see `docs/APPLETS.md`), for the player (`Player`, `CoverArt`, `MediaButtons`, `MediaProgress`), for clocks
(`Clock`, `TickRing`, `TickScale`), for resizing (`ResizeGrips`: the edges and corners with their pointer shapes; windows and
desktop widgets use it, the owner does the resizing) and for dragging (`DragHandle`, `DragCard`, `ExternalDrag`). `qmldir` lists all of them. `TaskMenu` puts "Force quit" last, behind a line,
and asks in the menu itself before it acts. `PickerStrip`, `PickerSwatches` and `PickerFormats` (inside the colour window) work
from the keyboard: Tab between them, arrows within.

## Which one

| The user | Take |
|---|---|
| turns something on or off | `SwitchRow` |
| picks one of 2 to 5 short words | `Segmented` |
| picks one of many | `ChoiceRow` |
| picks by the look | `Tile`s in a grid |
| sets a quantity by feel | `LevelRow` |
| does the main thing here | one `TextButton { on: true }` |
| does something else | `TextButton` |
| did something that can be taken back | `Notice` with "Undo", no question before |
| does something dangerous | `Modal` with a verb, and the name of the thing |

## In Slint

`kit.slint` has `Cut`, `Cropped`, `Corners`, `CrossGrid`, `Tag`, `TickRuler`, `SectionHead`, `MetaStrip`, `Halftone`,
`TreeGroup`, `TreePage`, `TreeSection`, `Tile`, `Btn`, `SmallBtn`, `ResetBtn`, `Ask`, `ToggleCtl`, `Segmented`, `Dropdown`,
`Stepper`, `SliderCtl`, `TextCtl`, `SearchCtl`, `Press` and
`Folding` (folds what is in it away and back smoothly: `open`, `grow`, `live`). `Flows`, `Runner`, `MenuSheet` and `Hints`
are the running highlight and the menu of a window (see [motion.md](motion.md)).

`Stepper` with `editable` also takes a typed value: `edited(text)` on Return or on leaving the field, Escape gives it up.
`Dropdown` says `opened()` when its list is about to show: the place to read the list anew.

Graphs, only in Slint so far:

| Part | For | Properties and signals |
|---|---|---|
| `CurveEditor` | a curve shaped by dragging its points; also by keys, the wheel and a double click | `points` (`CurvePoint`: x, y 0..1, label, name, value), `columns`, `rows` (`CurveMark`), `curve`, `area`, `guides`, `backdrop` (SVG commands in a square of 1000), `selected`, `free` (points move sideways too), `numbered`, `title`; `picked`, `moved`, `released`, `nudged`, `added`, `cleared`, `removed`, `wheeled`. Change the rows of `points` in place while one is dragged |
| `LevelMeter` | how loud something is now, standing; no QML or lying form yet | `level`, `peak` (0..1), `over`, `title` |

For windows with settings, these follow `part.section`, `part.nav`, `part.page` and `part.tint` of the style:

| Part | For | Properties |
|---|---|---|
| `Panel` | the rows of one section; a card when the style wants cards, else nothing | |
| `NavPage` | one page in a flat sidebar | `title`, `glyph`, `tint`, `here`, `before` (the gap above a new group), `clicked()` |
| `Glyph` | a picture of the shell's own set by its name in `glyphs.js`; the window calls `draw_glyphs!` once | `name`, `color` |
| `GlyphPlate` | a glyph on a coloured plate | `name`, `tint`, `tall` |
| `ScrollMark` | how far a page is scrolled | `scrolled`, `content` |

## Known gaps

- The lock screen cannot load `Kvarts.Controls`; it repeats the shape on its own.

## Inside KWin

KWin draws the Alt+Tab switcher and has no Quickshell. Such a picture says `import "kit"` and gets the same `Theme`, `Anim`,
`I18n`, `Config.get`, `Cut`, `Surface` and `Tag`: `scripts/kvarts-kwin-kit` copies them from the shell when the package is
staged. Another control is one word in its list, as long as it needs nothing of Quickshell. The values come from
`kwin-look.ini`, which `kvarts-configd` writes; call `Config.refresh()` when the picture opens.
