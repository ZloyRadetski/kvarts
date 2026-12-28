# Window frame packages

One folder = one style in Settings → Window decorations. `kvarts-wmdeco` turns it into a KWin
decoration and paints it with the current Kvarts theme.

**How it is drawn.** Your QML is rendered once, offscreen, to pictures (`kvarts-deco`): the frame
in each state and each button in every state. Kvarts' own KWin plugin (`kwin/frame`, library
`org.kvarts.decoration`) paints them as nine slices — fixed corners, stretched edges and middle — every
frame, so the frame never stretches while a window is resized quickly (KWin's QML decorations do:
they repaint on a timer and scale the old picture meanwhile). The plugin also adds an invisible area
around every window that still resizes it (Settings → Window decorations → Grab area, 8 px by default),
so a thin border — or no frame at all — is easy to grab. Without the plugin the same pictures go to
an Aurorae SVG theme, which has no such area.
What this means for your style:

* The frame is cut at `radius` (or `border`, whichever is larger) from the sides and bottom and at
  `title_h` from the top. Anything between the corners must look the same along the edge — a gradient
  across the title bar is fine, a picture in the middle of it is not.
* The title text and the window icon are drawn by KWin (`align`, `show_title`), not by `Frame.qml`.
* Centre buttons work with the Kvarts plugin; with the Aurorae fallback they go to the right.
* `engine = "qml1"` keeps the old live QML engine for a style that needs it (it stretches while resizing).

* `kvarts.toml` — the manifest (see `../README.md`, `slot = "decoration"`) and the layout in `[frame]`:

  ```toml
  [frame]
  layout = "close,minimize,maximize||"   # LEFT|CENTRE|RIGHT, comma lists of:
                                          # close minimize maximize pin above below shade help menu appmenu spacer
  title_h = 32          # title bar height, px: at least btn_size + 8
  border = 1            # side/bottom border, px
  radius = 10           # corner rounding; -1 = the global theme's (the user's slider overrides both)
  btn_size = 24         # side of the square that answers the click (20 at least) and gap, px
  btn_gap = 2
  align = "center"      # title text: left | center | right
  show_title = true
  icons = "hover"       # symbols on buttons: always | hover | never (Button.qml decides what that means)
  engine = "qml"        # qml (default, rendered to SVG) | qml1 (live QML) | breeze (KDE's own frame) | none
  ```

* `Frame.qml` — the background of the whole frame; its root gets `property QtObject pal`.
* `Button.qml` — one title-bar button; the root must be `DecorationButton` (`import org.kde.kwin.decoration`),
  it gets `pal` and `kind` (the names above). `hovered`, `pressed`, `toggled`, `enabled` come from KWin.
* Any other `.qml` in the folder is copied along, so a style can be split into parts.

`pal` holds the theme colours for the window's current state — `bg fg line accent red hover well` —
plus `act` (active window), `max` (maximised), `radius border titleHeight buttonSize gap icons`.
`pal.style` is the style of the parts of the rice in use, the same tree as `Style.data` in the shell
(`pal.style.button.hover.fill`, `pal.style.material.window.line`; keys in `rices/kvarts/style.toml`). It is null
with `engine = "qml1"`: ask before you use it.
Hard-code colours instead where your style wants its own (see `retro/`).

KDE Store window decorations (Aurorae SVG themes) work too: install the archive in Settings,
they show up as extra cards.
