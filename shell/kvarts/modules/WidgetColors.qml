import QtQuick
import Quickshell.Io
import Kvarts 1.0

// The colours desktop widgets are drawn with over one wallpaper: the theme's, those of the picture (kvarts-cutout
// palette: { dominant, accent, light, dark, tones, size }), and the ink for text with no plate under it.
Item {
    id: root
    property string picture                  // "" while it changes: the last answer stays
    property bool wanted: false              // nothing runs while nobody asks
    property size area                       // the desktop the picture covers
    property string inkMode: "auto"          // "auto" by the brightness in that place, "dark", "light"
    property var palette: ({})

    // for the colour options that follow the theme; a colour property signals only when it really changes
    readonly property var themeColors: ({ "accent": String(Theme.accent), "ink-bright": String(Theme.inkBright), "ink": String(Theme.ink),
        "dim": String(Theme.dim), "gold": String(Theme.gold), "red": String(Theme.red), "paper": String(Theme.paper), "well": String(Theme.well) })

    function light(c) { return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b }
    readonly property color lightInk: light(Theme.inkBright) > light(Theme.paper) ? Theme.inkBright : Theme.paper
    readonly property color darkInk: light(Theme.inkBright) > light(Theme.paper) ? Theme.paper : Theme.inkBright
    // the picture covers the desktop and is cut at the edges (PreserveAspectCrop); `tones` is a 32x32 grid of it
    function brightAt(rect) {
        const t = palette.tones, size = palette.size
        if (!t || !size || area.width <= 0 || area.height <= 0) return false
        const k = Math.max(area.width / size[0], area.height / size[1])
        const w = size[0] * k, h = size[1] * k, n = 32
        const at = (v, from, len) => Math.max(0, Math.min(n - 1, Math.floor((v - from) / len * n)))
        const l = at(rect.x, (area.width - w) / 2, w), r = at(rect.x + rect.width - 1, (area.width - w) / 2, w)
        const u = at(rect.y, (area.height - h) / 2, h), d = at(rect.y + rect.height - 1, (area.height - h) / 2, h)
        let sum = 0
        for (let j = u; j <= d; j++) for (let i = l; i <= r; i++) sum += t[j * n + i]
        return sum / ((r - l + 1) * (d - u + 1)) > 140
    }

    property string paletteFor: ""
    readonly property string paletteWant: wanted && picture ? picture : ""
    // the picture asked for has had its answer, good or not
    property bool answered: false
    onPaletteWantChanged: nextPalette()
    Component.onCompleted: nextPalette()
    function nextPalette() {
        if (colorist.running || !paletteWant || paletteWant === paletteFor) return
        paletteFor = paletteWant
        answered = false
        colorist.answer = null
        colorist.command = ["kvarts-cutout", "palette", paletteWant]
        colorist.running = true
    }
    Process {
        id: colorist
        property var answer
        stdout: SplitParser { onRead: line => { try { colorist.answer = JSON.parse(line) } catch (e) { colorist.answer = null } } }
        onExited: {
            const current = root.paletteFor === root.paletteWant
            if (current && answer && answer.dominant) root.palette = answer
            else if (!current) root.paletteFor = ""
            root.answered = current
            root.nextPalette()
        }
    }
}
