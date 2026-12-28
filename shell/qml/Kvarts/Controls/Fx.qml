import QtQuick
import Kvarts 1.0

// Plays the animation package chosen for an event (anim.<event>) on a popup's content item, both ways:
// in when `shown` turns true, out when it turns false. Bind the popup's visibility to `active`, so it
// stays up while the out animation runs:
//     Fx { id: fx; target: pane; shown: open; event: "menu"; edge: bar.pos }
//     visible: fx.active
// An effect package is one Effect.qml (see packages/animations/README.md): it maps progress `p`
// (0 hidden … 1 shown) to opacity / scale / shift / rotation; the duration and curve come from Settings.
Item {
    id: fx
    required property Item target
    property bool shown: false
    property string event: "menu"
    property string edge: "bottom"          // bottom | top | left | right | top-left | top-right | bottom-left | bottom-right | none
    property real originX: -1               // optional explicit transform origin X (>= 0 overrides edge)
    property real originY: -1               // optional explicit transform origin Y (>= 0 overrides edge)
    property real p: 0                      // progress; set once at start, then only animated
    readonly property bool active: shown || p > 0.001 || run.running
    // with "less motion" every effect is a plain fade
    readonly property bool still: Anim.less
    readonly property bool stagger: !still && !!(eff && eff.stagger === true)
    readonly property bool reverseStagger: edge.indexOf("bottom") >= 0
    // Fraction of card height revealed while staggering, in and out alike (closing plays the opening backwards)
    readonly property real revealFrac: stagger ? Math.min(1, 0.12 + 0.88 * Math.pow(Math.max(0, p), 0.78)) : 1
    readonly property string url: Config.get("pkg.fx." + event, "")

    // Per-item staggered animation helpers (pass `fx.p` explicitly so QML re-evaluates every frame).
    // `pivot`: optional row index closest to the cursor (-1 uses edge: bottom->count-1, else 0).
    function itemT(pv, index, count, pivot) {
        if (!stagger) return 1
        const n = Math.max(1, count)
        const pRow = (pivot !== undefined && pivot >= 0) ? Math.min(n - 1, pivot) : (reverseStagger ? (n - 1) : 0)
        const rank = Math.abs(index - pRow)
        const maxRank = Math.max(1, pRow, (n - 1) - pRow)
        const span = Math.min(0.58, Math.max(0.28, maxRank * 0.055))
        const win = 1.0 - span
        const delay = (rank / maxRank) * span
        return Math.max(0, Math.min(1, (pv - delay) / Math.max(0.15, win)))
    }

    function itemBack(t) {
        const s = 2.05
        const u = t - 1.0
        return 1.0 + (s + 1.0) * u * u * u + s * u * u
    }

    function itemScale(pv, index, count, pivot) {
        if (!stagger) return 1
        const t = itemT(pv, index, count, pivot)
        return 0.72 + 0.28 * itemBack(t)
    }

    function itemOpacity(pv, index, count, pivot) {
        if (!stagger) return 1
        const t = itemT(pv, index, count, pivot)
        return Math.min(1, t * 2.2)
    }

    function itemDy(pv, index, count, pivot) {
        if (!stagger) return 0
        const t = itemT(pv, index, count, pivot)
        const n = Math.max(1, count)
        const pRow = (pivot !== undefined && pivot >= 0) ? Math.min(n - 1, pivot) : (reverseStagger ? (n - 1) : 0)
        const dir = index < pRow ? 1 : -1
        return (1.0 - itemBack(t)) * 6.0 * dir
    }
    property QtObject eff: null
    visible: false

    function load() {
        if (eff) eff.destroy()
        eff = null
        if (!url) return
        const c = Qt.createComponent(url)
        if (c.status === Component.Ready) eff = c.createObject(fx)
        else console.warn("kvarts fx", event, url, c.errorString())
    }
    function reset() {
        run.stop()
        p = 0
    }
    onUrlChanged: load()
    Component.onCompleted: { p = shown ? 1 : 0; load(); target.transform = [sc, rot, tr] }
    onShownChanged: {
        run.stop()
        const d = Anim.dur(event) * (eff && eff.stretch !== undefined && !still ? eff.stretch : 1)
        if (d <= 0 || !eff || eff.instant === true) { p = shown ? 1 : 0; return }
        run.from = p; run.to = shown ? 1 : 0
        run.duration = Math.max(1, d * Math.abs(run.to - p))
        run.easing.type = Anim.curve(event)
        run.start()
    }
    NumberAnimation { id: run; target: fx; property: "p" }

    readonly property real dirX: edge.indexOf("left") >= 0 ? -1 : (edge.indexOf("right") >= 0 ? 1 : 0)
    readonly property real dirY: edge.indexOf("top") >= 0 ? -1 : (edge.indexOf("bottom") >= 0 ? 1 : 0)
    // Software renderer cannot run GLSL ShaderEffect (e.g. `ink`): fall back to smooth fade + edge slide + subtle scale
    readonly property bool sw: GraphicsInfo.api === GraphicsInfo.Software
    readonly property bool swShaderFallback: sw && !!eff && eff.shader !== undefined
    Binding { target: fx.eff; when: !!fx.eff; property: "p"; value: fx.p }
    Binding { target: fx.eff; when: !!fx.eff; property: "entering"; value: fx.shown }
    Binding { target: fx.eff; when: !!fx.eff; property: "dirX"; value: fx.dirX }
    Binding { target: fx.eff; when: !!fx.eff; property: "dirY"; value: fx.dirY }
    Binding { target: fx.eff; when: !!fx.eff; property: "w"; value: fx.target.width }
    Binding { target: fx.eff; when: !!fx.eff; property: "h"; value: fx.target.height }
    Binding { target: fx.target; property: "opacity"; value: fx.still || fx.swShaderFallback ? fx.p : (fx.eff ? fx.eff.opacity : 1) }

    // an effect with a `shader` draws the item itself while it moves (packages/animations/README.md)
    readonly property bool shading: !fx.still && !fx.sw && !!eff && eff.shader !== undefined && (run.running || (p > 0.001 && p < 0.999))
    Component {
        id: shaded
        ShaderEffect {
            property var source
            property real p: fx.p
            property size size: Qt.size(width, height)
            property point origin: Qt.point(0.5 + 0.3 * fx.dirX, 0.5 + 0.3 * fx.dirY)
            property color tint: Theme.accent
            fragmentShader: fx.eff ? fx.eff.shader : ""
        }
    }
    Binding { target: fx.target; property: "layer.effect"; value: shaded; when: fx.shading }
    Binding { target: fx.target; property: "layer.enabled"; value: true; when: fx.shading }

    // transforms grow from the side or corner the popup comes from
    readonly property real ox: originX >= 0 ? originX : (edge.indexOf("left") >= 0 ? 0 : (edge.indexOf("right") >= 0 ? target.width : target.width / 2))
    readonly property real oy: originY >= 0 ? originY : (edge.indexOf("top") >= 0 ? 0 : (edge.indexOf("bottom") >= 0 ? target.height : target.height / 2))
    Scale { id: sc; origin.x: fx.ox; origin.y: fx.oy
            xScale: fx.still ? 1 : fx.swShaderFallback ? (0.94 + 0.06 * fx.p) : (fx.eff ? (fx.eff.xScale !== undefined ? fx.eff.xScale : fx.eff.scale) : 1)
            yScale: fx.still ? 1 : fx.swShaderFallback ? (0.94 + 0.06 * fx.p) : (fx.eff ? (fx.eff.yScale !== undefined ? fx.eff.yScale : fx.eff.scale) : 1) }
    Rotation { id: rot; origin.x: fx.ox; origin.y: fx.oy
               axis: fx.eff && fx.eff.axis !== undefined ? fx.eff.axis : Qt.vector3d(0, 0, 1)
               angle: fx.still || fx.swShaderFallback ? 0 : (fx.eff && fx.eff.angle !== undefined ? fx.eff.angle : 0) }
    Translate { id: tr
                x: fx.still ? 0 : fx.swShaderFallback ? ((1 - fx.p) * 18 * fx.dirX) : (fx.eff ? fx.eff.dx : 0)
                y: fx.still ? 0 : fx.swShaderFallback ? ((1 - fx.p) * 18 * fx.dirY) : (fx.eff ? fx.eff.dy : 0) }
}
