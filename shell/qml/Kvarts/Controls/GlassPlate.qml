import Quickshell
import QtQuick
import Kvarts 1.0

// Tells KWin where the glass of this window is: as large as its parent, wherever that moves or grows. `Surface` puts one
// under itself when its material is glass.
// Followed frame by frame while the window draws, so an animation of any kind is followed too and a still window costs nothing.
Item {
    id: plate
    property real size: 0           // the corners named in `corners`
    property real others: 0
    property int corners: 15
    readonly property var win: QsWindow.window
    // a window that paints its own picture behind the plates (`glass: false`) has nothing for KWin to blur
    readonly property bool behind: !!win && win.glass !== false
    // unless it hands that picture over (`glassPicture`, a ShaderEffectSource): then the glass is drawn here
    readonly property var picture: !behind && win && GraphicsInfo.api !== GraphicsInfo.Software ? win.glassPicture ?? null : null
    readonly property bool usable: behind || !!picture
    property var matter: null       // the material, for the glass drawn here; KWin reads its own
    property bool on: false
    property var held: null         // the window that knows the region
    property real seen: 0

    anchors.fill: parent

    Region { id: region }

    function solid() {
        let o = 1
        for (let i = plate; i; i = i.parent) { if (!i.visible) return 0; o *= i.opacity }
        return o
    }
    function put(now) {
        if (now === on && held === win) return
        if (held && held !== win) Glass.put(held, region, false)
        on = now
        held = win
        Glass.put(win, region, now)
    }
    function measure() {
        if (!behind) return
        const o = solid()
        // what fades away loses its glass at once: KWin fades it by itself, and a blur under nothing would be seen
        const leaving = o < seen - 0.001 || o < 0.02
        seen = o
        if (leaving) { put(false); if (o >= 0.02) rest.restart(); return }
        if (!rest.running) follow()
    }
    property int _x: -99999
    property int _y: -99999
    property int _w: -1
    property int _h: -1
    property int _r1: -1
    property int _r2: -1
    property int _r4: -1
    property int _r8: -1

    function follow() {
        const r = plate.mapToItem(null, 0, 0, width, height)
        const x = Math.round(r.x), y = Math.round(r.y)
        const w = Math.round(r.x + r.width) - x, h = Math.round(r.y + r.height) - y
        const scale = width > 0 ? r.width / width : 1
        const at = c => Math.round((corners & c ? size : others) * scale)
        const r1 = at(1), r2 = at(2), r4 = at(4), r8 = at(8)
        if (x !== _x) { _x = x; region.x = x }
        if (y !== _y) { _y = y; region.y = y }
        if (w !== _w) { _w = w; region.width = w }
        if (h !== _h) { _h = h; region.height = h }
        if (r1 !== _r1) { _r1 = r1; region.topLeftRadius = r1 }
        if (r2 !== _r2) { _r2 = r2; region.topRightRadius = r2 }
        if (r4 !== _r4) { _r4 = r4; region.bottomLeftRadius = r4 }
        if (r8 !== _r8) { _r8 = r8; region.bottomRightRadius = r8 }
        put(w > 0 && h > 0)
    }
    Loader {
        anchors.fill: parent
        active: !!plate.picture
        sourceComponent: GlassOver { art: plate.picture; matter: plate.matter; radius: plate.size }
    }
    Loader {
        anchors.fill: parent
        active: (plate.matter?.glow ?? 0) > 0
        sourceComponent: PressLight {
            win: plate.Window.window
            strength: plate.matter.glow
            radii: Qt.vector4d(plate.rounded(1), plate.rounded(2), plate.rounded(8), plate.rounded(4))
        }
    }
    function rounded(c) { return Math.min(corners & c ? size : others, width / 2, height / 2) }
    // faded only in part and stayed so
    Timer { id: rest; interval: 120; onTriggered: plate.follow() }

    Connections {
        target: plate.behind ? plate.Window.window : null
        function onAfterAnimating() { plate.measure() }
    }
    onBehindChanged: behind ? measure() : put(false)
    Component.onCompleted: measure()
    Component.onDestruction: if (held) Glass.put(held, region, false)
}
