import QtQuick
import Kvarts 1.0

// The answer to a press: a quiet wave that runs over a thing from the place where it was touched, as `[part.wave]` of the
// style says (strength 0: none). Press puts it into every button by itself; it lies on top, takes no clicks and costs
// nothing while nobody presses.
Item {
    id: wave
    property Item plate: parent         // the shape it stays in: a Cut, a Surface or a Rectangle, `parent` or a child of it
    property bool down: false
    readonly property bool own: plate === parent
    // a rectangle has a `radius`, a Cut a `drawn`
    readonly property real corner: !plate ? 0 : Math.min(Math.min(width, height) / 2, plate.drawn !== undefined ? plate.drawn : plate.radius || 0)
    readonly property color under: plate && plate.fill !== undefined ? plate.fill : plate && plate.color !== undefined ? plate.color : "transparent"
    x: own ? 0 : plate.x; y: own ? 0 : plate.y; z: 1000
    width: plate ? plate.width : 0; height: plate ? plate.height : 0

    property point at
    property real reach: 0
    property real shade: 0
    function start(where) {
        fade.stop()
        at = where
        const far = Math.hypot(Math.max(at.x, width - at.x), Math.max(at.y, height - at.y)) / 0.86
        grow.from = far * 0.15; grow.to = far
        shade = Style.wave.strength
        grow.restart()
    }
    // a short press still shows the whole of it
    function end() { if (shade > 0 && !hand.active && !down && !grow.running) fade.start() }
    onDownChanged: down && !hand.active ? start(Qt.point(width / 2, height / 2)) : end()
    PointHandler {
        id: hand
        acceptedButtons: Qt.LeftButton
        onActiveChanged: active ? wave.start(point.position) : wave.end()
    }
    NumberAnimation { id: grow; target: wave; property: "reach"; duration: Anim.ms(Style.wave.ms); easing.type: Easing.OutCubic; onFinished: wave.end() }
    NumberAnimation { id: fade; target: wave; property: "shade"; to: 0; duration: Anim.change }
    Loader {
        anchors.fill: parent
        active: wave.shade > 0
        sourceComponent: ShaderEffect {
            readonly property size box: Qt.size(width, height)
            readonly property point at: wave.at
            readonly property real corner: wave.corner
            readonly property real reach: wave.reach
            readonly property real bow: Theme.cutCorners ? 0 : 1
            readonly property color color: wave.under.a > 0.5 ? Theme.on(wave.under) : Theme.inkBright
            opacity: wave.shade
            fragmentShader: "wave.frag.qsb"
        }
    }
}
