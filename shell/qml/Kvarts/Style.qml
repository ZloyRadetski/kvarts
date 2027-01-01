pragma Singleton
import Quickshell
import QtQuick
import "style.js" as Standard

// How the parts look: the `style.toml` of the rice in use, checked and filled up by kvarts-configd, colours ready.
//   Style.slider.track            a number, a choice or a colour of a part (a new part: rices/kvarts/style.toml)
//   Style.slider.hover.track      the same under the pointer; also press, focus, off (not available), on
// The controls ask here; a package seldom needs to.
Singleton {
    id: root
    // Skip re-stringifying the ~25 KB style object whenever unrelated Config keys change during preview/updates
    readonly property var rawStyle: Config.get("style", Standard.data)
    property var _lastRaw: null
    property string text: JSON.stringify(Standard.data)
    onRawStyleChanged: {
        if (rawStyle === _lastRaw) return
        _lastRaw = rawStyle
        const next = JSON.stringify(rawStyle)
        if (next !== text) text = next
    }
    Component.onCompleted: {
        _lastRaw = rawStyle
        const next = JSON.stringify(rawStyle)
        if (next !== text) text = next
    }
    readonly property var data: JSON.parse(text)

    readonly property var size: data.size              // gaps, heights, corners; packages ask Theme for them
    readonly property var slider: data.slider
    readonly property var progress: data.progress
    readonly property var button: data.button
    readonly property var quiet: data.quiet
    readonly property var toggle: data.toggle
    readonly property var check: data.check
    readonly property var tabs: data.tabs
    readonly property var field: data.field
    readonly property var row: data.row
    readonly property var section: data.section        // how the rows of one card stand apart
    readonly property var tile: data.tile
    readonly property var tag: data.tag
    readonly property var scroll: data.scroll
    readonly property var shade: data.shade
    readonly property var label: data.label
    readonly property var wave: data.wave
    readonly property var press: data.press ?? Standard.data.press   // a daemon from before the key does not send it
    readonly property var folder: data.folder

    // Style.matter.menu → { kind, fill, line, radius, … }: what `Surface { material: "menu" }` is painted with
    // `dense` stands in for `fill` where glass cannot be: without KWin's effect, or on another plate of glass
    readonly property var matter: {
        const all = {}
        for (const name in data.material) {
            const m = data.material[name], t = Qt.color(m.tint)
            const fill = Qt.rgba(t.r, t.g, t.b, t.a * (m.kind === "solid" ? 1 : m.opacity))
            const glass = m.kind === "glass" || m.kind === "frosted"
            all[name] = Object.assign({}, m, { fill, glass, dense: glass ? Qt.rgba(t.r, t.g, t.b, Math.max(fill.a, 0.95)) : fill })
        }
        return all
    }
}
