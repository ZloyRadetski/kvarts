import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The iris of a camera with an eye of grain behind its blades. The more is watched and listened to, the wider it stands open.
//     Iris { width: 250; height: 250; open: 2 / 3 }
Item {
    id: root
    property real open: 0
    property real at: 0                  // how far it has come
    implicitWidth: 250; implicitHeight: 250
    onOpenChanged: turn()
    Component.onCompleted: turn()
    function turn() { if (Anim.on && !Anim.less) turning.restart(); else at = open }
    function play() { at = 0; turn(); eye.play() }
    NumberAnimation { id: turning; target: root; property: "at"; to: root.open; duration: Anim.ms(700); easing.type: Easing.OutCubic }

    readonly property real k: Math.min(width, height) / 250
    Grain {
        id: eye
        anchors.centerIn: parent; width: 144 * root.k; height: width; grain: 6
        cell: (x, y, w) => {
            const r = Math.hypot(x - w / 2, y - w / 2) / root.k, glint = Math.hypot(x - w / 2 + 14, y - w / 2 + 14) / root.k
            return r > 72 || glint < 9 ? null : [r < 20 ? 0.9 : 1.2 + 2.2 * Math.min(1, (r - 18) / 40), 0, r / 72]
        }
    }
    Canvas {
        anchors.centerIn: parent; width: 250 * root.k; height: width
        readonly property var watched: [root.at, Theme.paper, Theme.dim, width]
        onWatchedChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), rim = 118, hole = 4 + 66 * root.at, step = Math.PI / 4, twist = 0.5 + root.at * 0.35
            c.reset(); c.scale(root.k, root.k); c.translate(125, 125)
            c.fillStyle = Theme.paper; c.strokeStyle = Theme.dim; c.lineWidth = 1; c.lineJoin = "round"
            const put = (r, a) => [r * Math.cos(a), r * Math.sin(a)]
            for (let i = 0; i < 8; i++) {
                const a = i * step + twist
                c.beginPath(); c.moveTo(...put(hole, a)); c.lineTo(...put(hole, a + step)); c.lineTo(...put(rim, a + step + 0.95)); c.lineTo(...put(rim, a + 0.95)); c.closePath()
                c.fill(); c.stroke()
            }
            c.strokeStyle = Theme.faint
            for (let i = 0; i < 72; i++) {
                const a = i * Math.PI / 36
                c.beginPath(); c.moveTo(...put(rim + 1, a)); c.lineTo(...put(rim + (i % 9 ? 4 : 7), a)); c.stroke()
            }
        }
    }
}
