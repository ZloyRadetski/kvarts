import QtQuick
import Kvarts 1.0

// The sound of the system, in one of fourteen looks. Any size: as many bars as fit, stretched to fill the width; the round
// looks take the largest circle that fits.
Item {
    id: root
    readonly property int cols: 14
    readonly property int rows: 4
    readonly property int minCols: 4
    readonly property int minRows: 2
    // it is redrawn ~30 times a second: a blurred shadow of it would be redone as often
    readonly property bool noShadow: true

    property var cfg: ({})          // settings (options.toml), set by the desktop
    property var cfgSources: ({})   // where the colours of `cfg` come from, set by the desktop

    // a new wallpaper or theme changes the colour slowly
    property color shade: cfg.color || Theme.accent
    // but not a colour being picked by hand: that one follows the pointer
    Behavior on shade { enabled: Anim.on && root.cfgSources.color !== "own"; ColorAnimation { duration: 700 } }

    // the number of a look is its number in the shader: 0 and 1 are bars.frag, the others forms.frag
    readonly property var looks: ["bars", "line", "split", "dots", "segments", "wave", "ribbon", "curtain", "helix", "sparks", "frame", "radial", "orb", "spiral"]
    readonly property int look: Math.max(0, looks.indexOf(cfg.style))
    readonly property bool columns: [0, 2, 3, 4, 9].includes(look)     // one level per bar; the others are drawn through all bands
    // these also move by themselves, but only while something plays
    readonly property bool drifts: [6, 8, 9, 13].includes(look)
    readonly property bool flowing: [6, 8, 12].includes(look)          // soft shapes: a lone loud band must not tear them
    property real phase: 0
    readonly property real sens: cfg.sensitivity || 1.2
    readonly property real smooth: cfg.smoothing === undefined ? 0.6 : cfg.smoothing
    readonly property bool hideIdle: cfg.idle === "hide"

    // Nobody sees it while a window covers it (which is most of the time: a browser, a game): then it listens
    // to nothing and draws nothing, so the helper stops and the desktop surface is not redrawn 30 times a second.
    property bool covered: false    // set by the desktop: a window hides all of it
    // also hidden: the widget list keeps a preview of every widget alive, shown or not
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property bool quiet: preview || covered || !visible
    property bool watching: false
    function sync() {
        if (!quiet && !watching) { watching = true; Spectrum.watch() }
        else if (quiet && watching) { watching = false; Spectrum.unwatch() }
    }
    onQuietChanged: sync()
    Component.onCompleted: { sync(); layout(); if (preview) still() }
    // a spectrum as it is caught in the middle of a song
    function still() {
        lv = Array.from({ length: bandCount }, (_, i) => (0.8 - 0.45 * i / bandCount) * (0.25 + 0.75 * Math.abs(Math.sin(i * 0.23) * Math.cos(i * 0.071))))
        silent = false
        push()
    }
    Component.onDestruction: if (watching) Spectrum.unwatch()

    // What is drawn is kept per band (64 numbers), not per bar: the shader turns the bands into bars
    // or curves, so a frame is a handful of uniforms whatever the size and the number of bars.
    readonly property int bandCount: 64
    property var lv: new Array(64).fill(0)
    property var _work: new Array(64).fill(0)
    property int count: 0
    property bool silent: true      // every band at rest
    function step() {
        const k = bandCount, b = Spectrum.bands, act = Spectrum.active
        const cur = lv
        let moving = false, any = false
        for (let j = 0; j < k; j++) {
            // the highs are quieter by nature
            const want = act ? Math.min(1, b[j] * sens * (0.8 + 0.5 * j / k)) : 0
            const was = cur[j]
            // up quickly, down by the smoothing
            let now = want > was ? was + (want - was) * 0.7 : was * smooth + want * (1 - smooth)
            if (now < 0.002) now = 0
            if (now !== was) { cur[j] = now; moving = true }
            if (now !== 0) any = true
        }
        // nothing moves and nothing shows: nothing is sent to the GPU
        if (!moving) return
        silent = !any
        if (drifts && Anim.on) phase = (phase + 0.03 + 0.12 * mean()) % (200 * Math.PI)
        push()
    }
    function mean() { let s = 0; for (const v of lv) s += v; return s / bandCount }
    // to the GPU: the bands, or (with up to 64 bars) one slot per bar holding the loudest band that falls into it
    function push() {
        const k = bandCount, n = count
        let v = lv
        if (columns && n <= k) {
            v = _work
            for (let i = 0; i < k; i++) v[i] = 0
            for (let i = 0; i < n; i++) {
                const lo = Math.floor(i * k / n), hi = Math.max(lo + 1, Math.floor((i + 1) * k / n))
                let m = 0
                for (let j = lo; j < hi && j < k; j++) m = Math.max(m, lv[j])
                v[i] = m
            }
        } else if (flowing) {
            v = _work
            // weights 1 2 3 4 3 2 1 over the neighbours; past the ends the last band goes on
            for (let i = 0; i < k; i++) {
                let s = 0
                for (let d = -3; d <= 3; d++) s += (4 - Math.abs(d)) * lv[Math.max(0, Math.min(k - 1, i + d))]
                v[i] = s / 16
            }
        }
        const e = eff
        e.p3 = Qt.vector4d(phase, mean(), 0, 0)
        for (let g = 0; g < 16; g++) e["l" + g] = Qt.vector4d(v[4 * g], v[4 * g + 1], v[4 * g + 2], v[4 * g + 3])
    }
    onCountChanged: push()
    onLookChanged: push()
    Connections { target: Spectrum; enabled: !root.quiet; function onBandsChanged() { root.step() } }
    // silence is reported once and then nothing comes: the fall to rest is timed here
    Timer {
        interval: 33; repeat: true
        running: !root.quiet && !root.silent && !Spectrum.active
        onTriggered: root.step()
    }

    readonly property string origin: cfg.origin || "bottom"
    readonly property real gapPx: cfg.gap === undefined ? 3 : cfg.gap
    readonly property real barPx: cfg.bar_width || 8
    readonly property real floorPx: 2
    readonly property real gap: Math.min(gapPx, Math.max(0, (width - count) / Math.max(1, count - 1)))
    readonly property real bw: count > 0 ? (width - gap * (count - 1)) / count : 0
    readonly property real rad: cfg.rounded === false ? 0 : Math.min(bw / 2, 8)
    readonly property bool shown: !(hideIdle && silent)

    ShaderEffect {
        id: eff
        anchors.fill: parent
        visible: root.shown && (root.preview || !root.quiet) && width > 0 && height > 0
        blending: true
        fragmentShader: Qt.resolvedUrl(root.look < 2 ? "bars.frag.qsb" : "forms.frag.qsb")
        property size size: Qt.size(width, height)
        property color tint: root.shade
        property vector4d p1: Qt.vector4d(root.count, root.gap, root.bw, root.rad)
        property vector4d p2: Qt.vector4d(root.floorPx, root.origin === "center" ? 1 : root.origin === "top" ? 2 : 0,
                                          root.look, Math.max(2, Math.min(4, root.height / 40)))
        property vector4d p3
        property vector4d l0; property vector4d l1; property vector4d l2; property vector4d l3
        property vector4d l4; property vector4d l5; property vector4d l6; property vector4d l7
        property vector4d l8; property vector4d l9; property vector4d l10; property vector4d l11
        property vector4d l12; property vector4d l13; property vector4d l14; property vector4d l15
    }

    // as many bars as fit at the chosen width
    function layout() {
        count = Math.max(1, Math.min(400, Math.floor((width + gapPx) / (barPx + gapPx))))
    }
    onWidthChanged: layout()
    onGapPxChanged: layout()
    onBarPxChanged: layout()
}
