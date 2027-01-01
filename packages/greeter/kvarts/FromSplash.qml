import QtQuick

// The boot splash's last picture goes on here: the three facets of the mark move apart and go out, the full progress line
// becomes the line one types on. It is drawn from the splash's own pictures, by the arithmetic of
// packages/boot-splash/kvarts/splash.script: change both together, or the picture jumps when the login screen takes over.
Item {
    id: from
    // what scripts/kvarts-greeter read from the splash (`splash_facts`)
    required property var splash
    property real go: 0               // 0 the splash's last frame … 1 only the line is left, in its new place
    property rect line                // where the line ends
    property color ink                // …and its colour

    readonly property real dpr: Screen.devicePixelRatio || 1
    // Plymouth measures by the largest monitor and shows the middle of that picture on every other one
    readonly property var most: {
        let w = 0, h = 0
        for (const s of Application.screens) { w = Math.max(w, Math.round(s.width * s.devicePixelRatio)); h = Math.max(h, Math.round(s.height * s.devicePixelRatio)) }
        return { w: w || width * dpr, h: h || height * dpr }
    }
    readonly property int cell: splash.cells.reduce((best, c) => Math.abs(most.h / 144 - c) < Math.abs(most.h / 144 - best) ? c : best)
    readonly property int side: 32 * cell
    readonly property int below: (splash.mark ? Math.floor(side * 0.27) : 0) + (word.there ? 5 * cell + word.implicitHeight : 0)
    readonly property int bar: Math.max(2, Math.floor(most.h / 360 + 0.5))
    readonly property int barWidth: Math.floor(Math.min(splash.bar_width * most.h / 1080, most.w * 0.8))
    function picture(name) { return "file://" + splash.dir + "/" + name + ".png" }
    function mix(a, b) { return a + (b - a) * go }

    Rectangle { anchors.fill: parent; color: from.splash.background; opacity: 1 - from.go }
    component Facet: Image {
        required property string name
        required property point way     // along its own slanted edge, away from the others
        visible: Boolean(from.splash.mark)
        source: visible ? from.picture("mark-" + name + "-" + from.cell) : ""
        width: from.side / from.dpr; height: width
        x: from.width / 2 - width / 2 + way.x * from.go * 18 * from.cell / from.dpr
        y: from.height / 2 - height / 2 + way.y * from.go * 18 * from.cell / from.dpr
        opacity: 1 - Math.min(1, from.go * 1.25)
    }
    Facet { name: "left"; way: Qt.point(-0.75, 0.66) }
    Facet { name: "top"; way: Qt.point(0.75, -0.66) }
    Facet { name: "bottom"; way: Qt.point(0.73, 0.69) }
    Image {
        id: word
        readonly property bool there: from.splash.wordmark !== ""
        source: there ? from.picture("wordmark") : ""
        width: implicitWidth / from.dpr; height: implicitHeight / from.dpr
        x: from.width / 2 - Math.floor(implicitWidth / 2) / from.dpr
        y: from.height / 2 + ((from.splash.mark ? Math.floor(from.side * 0.27) : 0) + 5 * from.cell) / from.dpr
        opacity: 1 - Math.min(1, from.go * 2)
    }
    Rectangle {
        visible: Boolean(from.splash.progress)
        width: from.mix(from.barWidth / from.dpr, from.line.width); height: from.mix(from.bar / from.dpr, from.line.height)
        x: from.mix(from.width / 2 - Math.floor(from.barWidth / 2) / from.dpr, from.line.x)
        y: from.mix(from.height / 2 + (from.below + 10 * from.cell) / from.dpr, from.line.y)
        color: Qt.tint(from.splash.ink, Qt.rgba(from.ink.r, from.ink.g, from.ink.b, from.go))
    }
}
