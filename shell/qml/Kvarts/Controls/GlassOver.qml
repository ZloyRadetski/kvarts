import QtQuick
import Kvarts 1.0

// Glass for a window that paints its own picture (`glassPicture` of the window: a ShaderEffectSource of it): KWin only knows
// what lies behind windows. `GlassPlate` makes one by itself, a package never needs this.
// A still plate is kept as a picture and costs nothing until it moves or the wallpaper changes.
ShaderEffect {
    id: over
    required property var art
    property var matter: null
    property real radius: 0
    readonly property Item page: art ? art.sourceItem : null
    property size size: Qt.size(width, height)
    property point at
    property size area: page ? Qt.size(page.width, page.height) : Qt.size(1, 1)
    property real ratio: 1
    // a large plate is thicker than a small one: `thickness` in kwin/glass/liquid.h
    readonly property real thick: {
        const s = Math.max(0, Math.min(1, (Math.min(width, height) - 48) / 372))
        return 1 + (matter?.kind === "glass" ? matter.depth ?? 0 : 0) * (s * s * (3 - 2 * s) * 0.4 - 0.2)
    }
    property real blur: (matter?.blur ?? 0.5) * 28 * thick
    property real edge: matter?.kind === "glass" ? matter.edge * thick : 0
    property real refraction: matter?.kind === "glass" ? matter.refraction : 0
    property real rim: matter?.kind === "glass" ? matter.rim : 0
    property real dim: 1 - (matter?.dim ?? 0)
    property real saturation: matter?.saturation ?? 1
    property real cut: Theme.cutCorners ? 1 : 0
    property real ramp: Theme.continuousCorners ? 1 : 0
    property real adapt: matter?.kind === "glass" ? 1 : 0
    property real spill: matter?.kind === "glass" ? matter.spill ?? 0 : 0
    fragmentShader: "glass.frag.qsb"
    layer.enabled: true

    function follow() {
        if (!page || width <= 0) return
        const r = over.mapToItem(page, 0, 0, width, height), k = r.width / width
        if (Math.abs(r.x - at.x) > 0.01 || Math.abs(r.y - at.y) > 0.01) at = Qt.point(r.x, r.y)
        if (Math.abs(k - ratio) > 0.0001) ratio = k
    }
    Connections {
        target: over.Window.window
        function onAfterAnimating() { over.follow() }
    }
    Component.onCompleted: follow()
}
