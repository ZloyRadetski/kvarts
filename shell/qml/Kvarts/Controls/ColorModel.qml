import QtQuick
import Kvarts 1.0
import "colors.js" as Colors

// The logic of the colour picker, without a look: what a picker package gets as `picker` (packages/README.md).
// The window makes one per request; a package reads it and calls it, and never talks to the daemon.
//   While the mouse drags: setHue / setValue / setAlpha / setSaturationValue / setHueSaturation,
//   then commit() on release, or cancel() when the drag is taken away.
//   A finished choice in one call: choose("#rrggbb"), enter("oklch(…)").
Item {
    id: root
    visible: false

    // set by the window
    property string original: ""      // the colour before the picker was opened, may be empty
    property bool alpha: false        // may the colour be transparent
    property string size: "medium"    // "small" | "medium" | "large": the user's choice of picker size
    property var formats: Colors.formats
    property string format: "hex"
    property bool eyedropper: true    // show the button
    property bool themeColors: true
    property var palette: []          // of the asker, instead of the theme's colours
    property var userPalette: []
    property var recent: []

    // the colour now, read only for a package: hue 0…360, the rest 0…1
    property real hue: 0
    property real saturation: 0
    property real value: 0
    property real opacityValue: 1
    readonly property string hex: Colors.hex(Colors.withAlpha(Colors.fromHsv(hue, saturation, value), alpha ? Math.round(opacityValue * 255) : 255))
    readonly property color color: Colors.qml(hex)
    readonly property string notation: formats.indexOf(format) >= 0 ? format : (formats[0] || "hex")
    readonly property string text: Colors.format(Colors.withAlpha(Colors.fromHsv(hue, saturation, value), alpha ? Math.round(opacityValue * 255) : 255), notation)
    readonly property bool picking: waiting

    // ready colours, in the order to show them: [{ title, colors: ["#rrggbb" | "#rrggbbaa", …] }]
    readonly property var themeList: [Theme.well, Theme.paper, Theme.plate, Theme.ink, Theme.inkBright, Theme.accent, Theme.red, Theme.gold]
        .map(c => Colors.hex([c.r, c.g, c.b].map(x => Math.round(x * 255))))
    readonly property var swatches: [
        { title: palette.length > 0 ? I18n.tr("Suggested") : I18n.tr("Theme colors"), colors: palette.length > 0 ? palette : (themeColors ? themeList : []) },
        { title: I18n.tr("Your palette"), colors: userPalette },
        { title: I18n.tr("Recent"), colors: recent }
    ].filter(g => g.colors.length > 0)

    // for the window: every new colour, a drag included
    signal changed(string color)

    property string kept: ""          // the last colour that was not a drag
    property var keptParts: [0, 0, 0, 1]
    property bool waiting: false      // for the eyedropper

    function setHue(h) { hue = Math.max(0, Math.min(359.9, h)); changed(hex) }
    function setSaturationValue(s, v) { saturation = unit(s); value = unit(v); changed(hex) }
    // a colour wheel: on black every hue and saturation looks the same, so it comes up bright
    function setHueSaturation(h, s) { hue = ((h % 360) + 360) % 360; saturation = unit(s); if (value < 0.05) value = 1; changed(hex) }
    function setValue(v) { value = unit(v); changed(hex) }
    function setAlpha(a) { opacityValue = unit(a); changed(hex) }
    function commit() { keep(hex); changed(kept) }
    function cancel() {
        hue = keptParts[0]; saturation = keptParts[1]; value = keptParts[2]; opacityValue = keptParts[3]
        changed(kept)
    }
    // a ready colour, "#rrggbb" or "#rrggbbaa"
    function choose(text) { return enter(text) }
    // any notation the user may type; false when it is not a colour
    function enter(text) {
        const c = Colors.parse(text)
        if (!c) return false
        take(c, false)
        return true
    }
    // back to the colour from before
    function revert() { load(original); keep(original); changed(original) }
    function setFormat(f) { format = f }
    function nextFormat() { format = formats[(formats.indexOf(notation) + 1) % formats.length] }
    function pickScreen() { if (waiting) return; waiting = true; Windows.pickColor() }
    function copy() { clip.text = text; clip.selectAll(); clip.copy() }

    function unit(x) { return Math.max(0, Math.min(1, x)) }
    function keep(text) { kept = text; keptParts = [hue, saturation, value, opacityValue] }
    function load(text) {
        const c = Colors.parse(text) || Colors.parse(String(Theme.ink))     // nothing chosen yet: start from a theme colour
        const hsv = Colors.toHsv(c)
        if (hsv[1] > 0) hue = hsv[0]
        saturation = hsv[1]; value = hsv[2]
        opacityValue = alpha && Colors.parse(text) ? Colors.alphaOf(c) / 255 : 1
    }
    // `keepAlpha`: a colour from the screen says nothing about transparency
    function take(c, keepAlpha) {
        const hsv = Colors.toHsv(c)
        if (hsv[1] > 0) hue = hsv[0]
        saturation = hsv[1]; value = hsv[2]
        if (alpha && !keepAlpha) opacityValue = Colors.alphaOf(c) / 255
        commit()
    }
    Component.onCompleted: { load(original); keep(original) }

    TextEdit { id: clip; visible: false }
    // the answer goes to every picker: only the one that asked takes it
    Connections {
        target: Windows
        enabled: root.waiting
        function onColorPicked(color) {
            root.waiting = false
            const c = Colors.parse(color)
            if (c) root.take(c, true)
        }
    }
}
