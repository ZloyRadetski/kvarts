import QtQuick
import Kvarts 1.0

// The light of a press on glass: it comes up inside the plate under the pointer, spreads, follows while held and dies away.
// A plate near the pressed one is lit on the side that faces it. `glow` of the material is how strong. It costs nothing
// while nothing is pressed.
Item {
    id: light
    property var win: null              // whose presses count
    property real strength: 0
    property vector4d radii             // top left, top right, bottom right, bottom left
    property point at
    property real reach: 0
    property real shade: 0
    property bool down: false
    readonly property real far: 220     // how far from the pointer it gets

    function touch(where, pressed) {
        const p = light.mapFromItem(null, where.x, where.y)
        const away = Math.hypot(Math.max(-p.x, 0, p.x - width), Math.max(-p.y, 0, p.y - height))
        if (pressed && away < far) {
            at = p
            if (down) return
            down = true
            fade.stop()
            shade = strength
            if (Anim.on && !Anim.less) grow.restart()
            else reach = far
        } else if (down) {
            down = false
            fade.restart()
        }
    }
    Connections {
        target: Glass
        function onTouched(win, at, down) { if (win === light.win) light.touch(at, down) }
    }
    NumberAnimation { id: grow; target: light; property: "reach"; from: light.far * 0.3; to: light.far; duration: Anim.ms(320); easing.type: Easing.OutCubic }
    NumberAnimation { id: fade; target: light; property: "shade"; to: 0; duration: Anim.ms(450); easing.type: Easing.OutQuad }

    Loader {
        anchors.fill: parent
        active: light.shade > 0 && GraphicsInfo.api !== GraphicsInfo.Software
        sourceComponent: ShaderEffect {
            readonly property size box: Qt.size(width, height)
            readonly property point at: light.at
            readonly property vector4d radii: light.radii
            readonly property real reach: light.reach
            readonly property real cut: Theme.cutCorners ? 1 : 0
            readonly property real ramp: Theme.continuousCorners ? 1 : 0
            readonly property color color: Theme.inkBright
            opacity: light.shade
            fragmentShader: "glow.frag.qsb"
        }
    }
}
