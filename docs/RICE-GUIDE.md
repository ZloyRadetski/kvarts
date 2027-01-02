# Writing a rice

A **rice** is a whole look of the desktop in one folder: colours, fonts, how buttons and panels are drawn, settings of the
look, and, if you want, your own taskbar or launcher and a wallpaper.

```
my-rice/
  kvarts.toml     who it is, what it builds on, which package stands where
  theme.toml      colours, fonts, shape
  theme-light.toml  the same in light, if the rice has a light look too
  settings.toml   values of settings
  style.toml      how the parts look
  parts/          pictures and QML for single parts
  wallpapers/     pictures
  packages/       your own taskbar, launcher and so on
  i18n/           translations
```

Only `kvarts.toml` is needed. What a rice does not say comes from the rice `kvarts`, the standard look, so a rice holds only
what differs. A person's own settings always lie over the rice.

## A first rice in five steps

1. **Make it.**

   ```
   kvarts-ctl rice new my-rice
   ```

   The folder is `~/.local/share/kvarts/rices/my-rice`. Its files hold short examples; take the `#` away from a line to use
   it. `--from <rice>` builds on another rice instead of the standard one.

2. **Choose it**, in Settings on the page *Rices* or with `kvarts-ctl rice use my-rice`. If your own settings cover
   something of the rice, `--take` puts them away.

3. **Change it** and watch: a saved file of the rice in use shows at once. For example, in `theme.toml`:

   ```toml
   [colors]
   accent = "#7fb4ff"

   [shape]
   radius = 14
   ```

   and in `style.toml`:

   ```toml
   [part.button]
   radius = 50
   ```

4. **Check it.**

   ```
   kvarts-ctl rice check ~/.local/share/kvarts/rices/my-rice
   ```

   Every mistake is said with its file and line. The same lines show on the rice's card in Settings and in the log of the
   settings service (`journalctl --user -u kvarts-configd`).

5. **Give it to others.**

   ```
   kvarts-ctl rice pack my-rice
   ```

   This checks the rice and makes `my-rice.tar.gz`, which installs with `kvarts-ctl rice install my-rice.tar.gz`. Hidden
   files and links do not go into it. You can also put the folder into a git repository and give its address to
   `rice install`; `rice update` then brings the newest version.

### Or start from what you see

Set the desktop up as you like it, then press **Save as a rice** in Settings on the page *Rices*, or run
`kvarts-ctl rice save my-rice --name "My rice"`. It keeps the chosen packages (your own are copied into the rice), colours,
style and look settings. It does not keep paths, network names, pinned programs, screens or other things about you, and it
takes the wallpaper only when you ask (`--wallpaper`). Your own panel parts and desktop widgets are not copied.

### See every part, and take its picture

`kvarts-ctl rice show` opens a window with every button, slider, menu and list in every state, drawn by the look in use; so
does "Every part" in Settings → Rices. `kvarts-ctl rice preview` draws your rice in use over its own wallpaper and writes
`preview.png` into it, the picture people see in the gallery; `rice save` does it by itself. The picture never shows your
wallpaper unless the rice brings it. A `preview.png` of your own, 960×600, is as good.

## kvarts.toml

```toml
id = "my-rice"          # the name of the folder: small letters, digits, - and _
name = "My rice"
description = "One sentence."
author = "You"
version = "0.1.0"
license = "GPL-3.0-or-later"
api = 1
kind = "rice"           # without this it is not a rice

extends = "liquid-glass"    # optional: another rice to build on
theme = "nord"              # optional: an installed theme, instead of theme.toml
wallpaper = "sea.jpg"       # which picture of wallpapers/, when there are several

[slots]                     # which package stands where, instead of the standard one
panel = "my-rice"
```

`rices/kvarts/kvarts.toml` lists every place there is in `[slots]`. A rice cannot choose the greeter or the boot splash:
changing them takes the password.

## theme.toml

```toml
[theme]
extends = "kvarts"      # the theme that gives what you leave out
variant = "dark"        # or "light"

[colors]
accent = "#7fb4ff"

[fonts]
ui = "Inter"
mono = "JetBrains Mono"

[shape]
radius = 14             # corners, in pixels
border = 1              # width of lines
cut = 1                 # 1: corners cut off, 0: round
continuous = 0          # 1: round corners curve in gently from the straight side, not as arcs
latin = 0
```

A rice can have a light look as well: put `theme-light.toml` beside `theme.toml`. It has the same form, starts from the
rice's own theme, and so holds only the colours that differ (and `variant = "light"`). Settings then show
**Appearance: Dark, Light** (`theme.mode`), and quick settings get a tile for it. Other programs are told as well.

The names of the colours are in [the lists below](#lists). Colours are `#rrggbb` or `#aarrggbb`. `style.toml` can
name only the colours of these lists; for a tone in between, give a colour with an opacity (`"accent@24"`).

## settings.toml

Values of settings, as the Settings app writes them:

```toml
[anim]
scale = 1.2
```

A rice may set what is about the look. It may not set what is about the person or the computer: keys, mouse, network, power,
privacy, which programs open what. Such a value is left out and `rice check` says so. The exact rule is in
[the lists below](#lists). The keys are in the files of `settings/`, one for each page of Settings.

Where a setting takes a picture, `"wallpapers/<file>"` means the one in your own folder, for example
`picture = "wallpapers/sea.jpg"` under `[lockscreen.kvarts]`.

## style.toml

How the parts look. Write only what differs from [the standard style](../rices/kvarts/style.toml), which gives every key a
value.

* A **colour** is a name from the theme (`"accent"`), a name with an opacity in per cent (`"ink-bright@12"`), `"#rrggbb"`,
  `"#rrggbbaa"` or `"none"`.
* A part may look different in a **state**: `[part.slider.hover]`, `.press`, `.focus`, `.off` (not available), `.on`
  (switched on, chosen). What a state does not say is as at rest.
* A **radius** is a share of the corner radius of the theme: 1 is as round as a panel, 0 is a right angle, and with 99 the
  ends become half circles.
* `frosted` and `glass` need the effect of the window manager; without it, and with *less transparency* turned on, they are
  drawn dense.

The keys are in [the lists below](#lists).

The Settings window follows the style too, and not only in colour:

```toml
[part.nav]
form = "list"    # every page in one list with coloured pictures; "tree": groups that unfold
[part.section]
form = "card"    # rows lie in cards; "ruled": lines across the sheet
[part.page]
form = "plain"   # no frame, no service lines, saving comes up as a bar; "sheet": the drawing sheet
```

`[part.tint]` has the colours of the plates behind the pictures of the pages.

## Pictures for parts

A button (with the icon button), a text field, a tile and a tag may take an SVG of yours as their plate, instead of the fill
and the hairline:

```toml
[part.button]
picture = "parts/button.svg"    # a file of this folder
slice = 12                      # or [left, top, right, bottom]: what keeps its shape when the plate is stretched

[part.button.hover]
picture = "parts/button-lit.svg"    # per state, as any other value; without it the one at rest is drawn
```

The corners within `slice` are not distorted, the sides and the middle stretch. `picture = ""` takes back the picture of a
rice below. Write colours as names, and they follow the theme and the state:

| In the SVG | Becomes |
|---|---|
| `currentColor` or `$fill` | the part's `fill` in that state |
| `$line`, `$text` | its `line` and `text` |
| `$ink`, `$accent`, … | that colour of the theme (the list is below) |

So `<rect fill="currentColor" stroke="$line"/>` follows `[part.button.hover] fill` by itself, and one file does for all
states. Where the hairline says something (the chosen button or tile, a field being typed in) it is drawn over the picture.

A picture is a drawing and nothing else. It must have `width` and `height` in pixels (up to 512) on `<svg>`, be no larger
than 64 KB, and use only `g`, `defs`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, gradients, `stop`,
`clipPath`, `symbol`, `use`, `title` and `desc` (in Inkscape save as "Plain SVG" and remove `<metadata>`). No scripts, event
attributes, `<style>`, images, DOCTYPE, or links and `url()` other than `#id`. The path must stay inside the rice and go
through no symbolic link. `rice check` names the file and line of what is wrong; the part then looks as without it.

Settings, the task manager and Qt and GTK programs do not draw pictures: they keep the colours and corners.

## Drawing a part with QML

A rice may draw a slider, a switch, the plate of a button and a progress bar itself:

```toml
[part.slider]
code = "parts/Slider.qml"
```

This is code, so installing such a rice asks the person first, like a package of code, and it loads only from the user's or
the system's Kvarts folders. The standard control keeps the pointer, the keys and what screen readers hear; your item only
draws, gets no input, and is as large as the part:

```qml
import QtQuick
import Kvarts 1.0

Item {
    id: me
    required property var part
    Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 4; color: Theme.faint }
    Rectangle { x: me.part.value * (me.width - me.part.mark); anchors.verticalCenter: parent.verticalCenter
                width: me.part.mark; height: width; radius: width / 2; color: Theme.accent }
}
```

| `code` of | `part` has |
|---|---|
| `[part.slider]` | `value`, `from` (0), `to` (1), `mark` (the value lies at `mark/2 + value * (width - mark)`), `pressed`, `hovered`, `focused`, `enabled`, `dim` |
| `[part.toggle]` | `checked`, `position` (0 выкл. … 1 вкл., между ними, пока ручку тащат), `pressed`, `focused`, `enabled` |
| `[part.button]` (the plate; the word and the icon stay) | `pressed`, `hovered`, `on`, `chosen`, `focused`, `enabled` |
| `[part.progress]` | `value` (0 to 1), `indeterminate`, `pulse` and `pulseWidth` (the moving piece, as shares of the width), `paused`, `enabled` |

If the file does not load, the standard part is shown and a line goes to the journal. It never runs in the password window,
the lock screen, the login screen or the boot splash.

## Packages of your own

A rice may bring packages in `packages/<kind>/<id>/`, for example `packages/panels/my-rice/`. The `id` must be the name of
the rice or start with it and a dash (`my-rice`, `my-rice-small`). A rice cannot bring a lock screen, greeter, boot splash
or password window. See `packages/README.md` for how a package is made.

A package may be only a **look of a shared part**. `Kvarts.Controls` has the whole `Taskbar`, `Launcher`,
`NotificationPopups` and `OsdPopup`; the package sets what differs, and everything else they do stays:

```qml
import Kvarts.Controls 1.0

Taskbar {
    capsules: true      // every group of parts on a plate of its own
    corner: 99
}
```

With `settings_from = "kvarts"` in its `kvarts.toml` the package uses the settings of the standard one. With
`turns_light = true` its glass may turn light over something bright (`flip`): `Taskbar` repaints itself. The properties you
can set are at the top of each of these files in `shell/qml/Kvarts/Controls/`, under "the look, for the package". The rice
`liquid-glass` does it this way.

A package that has code or asks for permissions is named to the person, who must agree before the rice is installed; so
is QML that draws a part.

## A catalogue of rices

A catalogue is a git repository with an `index.toml`; packages and rices are listed in it the same way:

```toml
[catalog]
name = "Community"

[[package]]
id = "my-rice"
slot = "rice"
name = "My rice"
version = "0.1.0"
author = "You"
description = "One sentence."
source = "https://example.com/my-rice.git"
```

The rice is in the root of the repository at `source`. A person who syncs the catalogue sees it among the packages and
installs it with the same question as `rice install`.

## Common mistakes

| What you see | Why, and what to do |
|---|---|
| The rice is not in the list | `kvarts.toml` is missing or is not valid TOML, or the folder is not in `~/.local/share/kvarts/rices/`. |
| "unknown key … did you mean …" | A slip in a name. The line is left out until it is right. |
| A colour has no effect | It is not a name from the list and not `#rrggbb`; or your own setting covers it (`rice use <id> --take`). |
| "a rice cannot set …" | The setting is about the person or the computer. It is left out. |
| "… must be a number", "… is not one of its choices" | The value is not of the right kind. Fix it: a rice with such a line cannot be installed or packed. |
| A package is refused | Its `id` does not start with the name of the rice, or it is of a kind a rice cannot bring. |
| TOML error | Words need quotes (`accent = "#fff000"`), and a table is written once. |

## Lists

<!-- made from the code; do not edit by hand: KVARTS_BLESS=1 cargo test -p kvarts-config rice_guide -->

### Colours of the theme

`accent`, `accent-ink`, `accent-soft`, `accent-soft-ink`, `ash`, `blue`, `blue-bright`, `button`, `dim`, `faint`, `gold`, `gold-bright`, `green`, `green-bright`, `ink`, `ink-bright`, `ink-soft`, `line`, `neutral`, `paper`, `plate`, `raised`, `red`, `red-bright`, `sheet`, `teal`, `teal-bright`, `violet`, `violet-bright`, `well`

### What a rice may not set

No setting whose key starts with `about.`, `autostart.`, `bluetooth.`, `capture.`, `catalog.`, `clipboard.`, `defaults.`, `display.`, `extensions.`, `file_picker.`, `general.`, `keyboard.`, `keys.`, `locale.`, `login.`, `looks.`, `mouse.`, `notifications.`, `picker.`, `polkit.`, `power.`, `privacy.`, `proxy.`, `record.`, `rice.`, `session.`, `shelf.`, `sound.`, `taskbar.`, `text.`, `time.`, `updates.`, `wifi.`, `wm.`; except `wm.deco_radius`, `wm.pin_border`, `notifications.time_line`, `looks.card_width`, `looks.tilt`, `looks.dim`, `looks.visible`.

### Keys of style.toml

The tables of parts (`part.*`) may also be written with a state: `hover`, `press`, `focus`, `off`, `on`.

#### `[size]`

| Key | Takes |
|---|---|
| `s1` | a number from 0 to 40 |
| `s2` | a number from 0 to 40 |
| `s3` | a number from 0 to 60 |
| `s4` | a number from 0 to 80 |
| `s5` | a number from 0 to 120 |
| `row` | a number from 28 to 96 |
| `item` | a number from 22 to 72 |
| `control` | a number from 22 to 64 |
| `head` | a number from 28 to 96 |
| `r_tile` | a number from 0 to 100 |
| `r_ctl` | a number from 0 to 100 |
| `r_tag` | a number from 0 to 100 |
| `r_toggle` | a number from 0 to 100 |

#### `[material.panel]`

| Key | Takes |
|---|---|
| `kind` | `solid`, `translucent`, `frosted`, `glass` |
| `tint` | a colour |
| `opacity` | a number from 0 to 1 |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `rim` | a number from 0 to 1 |
| `blur` | a number from 0 to 1 |
| `refraction` | a number from 0 to 1 |
| `edge` | a number from 0 to 60 |
| `dim` | a number from 0 to 1 |
| `saturation` | a number from 0 to 2 |
| `shadow` | a number from 0 to 1 |
| `spill` | a number from 0 to 1 |
| `depth` | a number from 0 to 1 |
| `flip` | a number from 0 to 1 |
| `glow` | a number from 0 to 1 |

#### `[material.menu]`, `[material.popup]`, `[material.card]`, `[material.window]`, `[material.tip]`, `[material.notice]`

| Key | Takes |
|---|---|
| `kind` | `solid`, `translucent`, `frosted`, `glass` |
| `tint` | a colour |
| `opacity` | a number from 0 to 1 |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `rim` | a number from 0 to 1 |
| `blur` | a number from 0 to 1 |
| `refraction` | a number from 0 to 1 |
| `edge` | a number from 0 to 60 |
| `dim` | a number from 0 to 1 |
| `saturation` | a number from 0 to 2 |
| `shadow` | a number from 0 to 1 |
| `spill` | a number from 0 to 1 |
| `depth` | a number from 0 to 1 |
| `glow` | a number from 0 to 1 |

#### `[part.button]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `text` | a colour |
| `radius` | a number from 0 to 100 |
| `opacity` | a number from 0 to 1 |
| `mark` | a colour |
| `mark_width` | a number from 0 to 6 |
| `picture` | the name of an `.svg` file of the rice, or `""` |
| `slice` | a number of pixels, or four: left, top, right, bottom |
| `code` | the name of a `.qml` file of the rice, or `""`; not per state |

#### `[part.quiet]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `text` | a colour |

#### `[part.toggle]`

| Key | Takes |
|---|---|
| `width` | a number from 24 to 80 |
| `height` | a number from 12 to 40 |
| `radius` | a number from 0 to 100 |
| `fill` | a colour |
| `line` | a colour |
| `knob` | a number from 4 to 36 |
| `knob_width` | a number from 0 to 60 |
| `knob_radius` | a number from 0 to 100 |
| `knob_color` | a colour |
| `mark` | `true` or `false` |
| `lens` | `true` or `false` |
| `code` | the name of a `.qml` file of the rice, or `""`; not per state |

#### `[part.check]`

| Key | Takes |
|---|---|
| `size` | a number from 10 to 28 |
| `radius` | a number from 0 to 100 |
| `fill` | a colour |
| `line` | a colour |
| `mark` | a colour |

#### `[part.tabs]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `plate` | a colour |
| `plate_line` | a colour |
| `plate_width` | a number from 0 to 6 |
| `plate_radius` | a number from 0 to 100 |
| `lens` | `true` or `false` |
| `text` | a colour |

#### `[part.field]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `text` | a colour |
| `hint` | a colour |
| `picture` | the name of an `.svg` file of the rice, or `""` |
| `slice` | a number of pixels, or four: left, top, right, bottom |

#### `[part.row]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `radius` | a number from 0 to 100 |
| `text` | a colour |

#### `[part.tile]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `text` | a colour |
| `line_width` | a number from 0 to 6 |
| `radius` | a number from 0 to 100 |
| `picture` | the name of an `.svg` file of the rice, or `""` |
| `slice` | a number of pixels, or four: left, top, right, bottom |

#### `[part.tag]`

| Key | Takes |
|---|---|
| `fill` | a colour |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `text` | a colour |
| `picture` | the name of an `.svg` file of the rice, or `""` |
| `slice` | a number of pixels, or four: left, top, right, bottom |

#### `[part.folder]`

| Key | Takes |
|---|---|
| `back` | a colour |
| `front` | a colour |
| `line` | a colour |
| `sheet` | a colour |
| `radius` | a number from 0 to 100 |

#### `[part.section]`

| Key | Takes |
|---|---|
| `form` | `ruled`, `card` |
| `fill` | a colour |
| `line` | a colour |
| `radius` | a number from 0 to 100 |
| `side` | a number from 0 to 40 |
| `pad` | a number from 4 to 32 |
| `gap` | a number from 8 to 64 |
| `split` | a number from 0 to 12 |

#### `[part.nav]`

| Key | Takes |
|---|---|
| `form` | `tree`, `list` |
| `plate` | a colour |
| `plate_line` | a colour |
| `plate_radius` | a number from 0 to 100 |
| `fill` | a colour |
| `radius` | a number from 0 to 100 |
| `text` | a colour |

#### `[part.page]`

| Key | Takes |
|---|---|
| `form` | `sheet`, `plain` |

#### `[part.tint]`

| Key | Takes |
|---|---|
| `blue` | a colour |
| `green` | a colour |
| `orange` | a colour |
| `yellow` | a colour |
| `red` | a colour |
| `pink` | a colour |
| `purple` | a colour |
| `teal` | a colour |
| `grey` | a colour |
| `text` | a colour |
| `radius` | a number from 0 to 100 |

#### `[part.scroll]`

| Key | Takes |
|---|---|
| `track` | a number from 1 to 16 |
| `fill` | a colour |
| `round` | `true` or `false` |
| `fade` | a number from 0 to 64 |

#### `[part.shade]`

| Key | Takes |
|---|---|
| `fill` | a colour |

#### `[part.slider]`

| Key | Takes |
|---|---|
| `track` | a number from 1 to 20 |
| `ticks` | `true` or `false` |
| `big` | a number from 0 to 64 |
| `gap` | a number from 3 to 40 |
| `round` | `true` or `false` |
| `fill` | a colour |
| `line` | a colour |
| `thumb` | `none`, `round`, `square`, `bar`, `pill` |
| `thumb_size` | a number from 4 to 48 |
| `thumb_width` | a number from 1 to 48 |
| `thumb_color` | a colour |
| `split` | a number from 0 to 12 |
| `lens` | `true` or `false` |
| `code` | the name of a `.qml` file of the rice, or `""`; not per state |

#### `[part.progress]`

| Key | Takes |
|---|---|
| `track` | a number from 1 to 20 |
| `round` | `true` or `false` |
| `fill` | a colour |
| `line` | a colour |
| `split` | a number from 0 to 12 |
| `code` | the name of a `.qml` file of the rice, or `""`; not per state |

#### `[part.label]`

| Key | Takes |
|---|---|
| `caps` | `true` or `false` |
| `track` | a number from 0 to 4 |
| `rule` | `true` or `false` |

#### `[part.press]`

| Key | Takes |
|---|---|
| `swell` | a number from -1 to 1.5 |

#### `[part.wave]`

| Key | Takes |
|---|---|
| `strength` | a number from 0 to 0.5 |
| `ms` | a number from 50 to 1000 |
<!-- end -->
