# Animation packages

One effect = one `Effect.qml` (a shader may come with it). The shell's `Fx` host animates a progress value `p` from 0 (hidden) to
1 (shown) — and back when closing — with the duration and curve the user picked for that event
(Settings → Animations); the effect only says what `p` means:

```qml
import QtQuick
QtObject {
    // set by the host
    property real p: 1               // 0 hidden … 1 shown
    property bool entering: true     // false while closing
    property real dirX: 0            // unit vector towards the side it comes from (the panel's edge)
    property real dirY: 1
    property real w: 0               // size of the animated item
    property real h: 0
    // read by the host
    readonly property real opacity: p
    readonly property real scale: 0.9 + 0.1 * p       // or xScale / yScale separately
    readonly property real dx: dirX * 16 * (1 - p)    // shift, px
    readonly property real dy: dirY * 16 * (1 - p)
    // optional: readonly property real angle; readonly property vector3d axis (rotation)
    // optional: readonly property bool instant: true  (no animation at all)
    // optional: readonly property real stretch: 2      (multiplies the chosen duration)
    // optional: readonly property url shader           (a compiled .qsb that draws the item while it moves)
}
```

Scaling and rotation happen around the edge the item comes from. Events today: `menu` (all drop-down
menus), `launcher`, `notify`. Window animations are KWin's effects (same page); scripted KWin effects
from the KDE Store can be installed there too.

## Shaders

`shader` points to a fragment shader compiled with `qsb --qt6` and shipped next to `Effect.qml`
(`ink/` is the example). It gets the item as `source` and the uniforms `p`, `size` (px), `origin`
(0…1, towards the side the item comes from) and `tint` (the theme's accent). It runs only while the item
moves; what is outside the item's bounds is not drawn during that time.

