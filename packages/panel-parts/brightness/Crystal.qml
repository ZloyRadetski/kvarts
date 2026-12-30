import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The battery as a crystal of quartz in grain: it is filled from below as high as the battery is charged.
//     Crystal { width: 170; height: 232; charge: 0.82 }
Item {
    id: root
    property real charge: 1
    property color color: Theme.inkBright
    implicitWidth: 170; implicitHeight: 232
    function play() { dust.play() }
    readonly property real k: Math.min(width / 170, height / 232)
    Grain {
        id: dust
        width: 170 * root.k; height: 232 * root.k; anchors.centerIn: parent
        grain: 6; color: root.color
        level: root.charge
        Behavior on level { enabled: Anim.on; NumberAnimation { duration: Anim.ms(500); easing.type: Easing.OutCubic } }
        cell: (px, py) => {
            const x = px / root.k, y = py / root.k, half = y < 60 ? 43 * (y - 4) / 56 : y > 176 ? 43 * (228 - y) / 52 : 43
            if (half < 3 || Math.abs(x - 85) > half - 2) return null
            const u = (x - 85) / half, z = u < -0.35 ? 0.55 : u < 0.53 ? 1 : 0.32
            return [1.1 + 1.9 * z, 0.9, 1 - (y - 4) / 224]
        }
    }
    Canvas {
        anchors.fill: dust
        readonly property var watched: [Theme.faint, width]
        onWatchedChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset(); c.scale(root.k, root.k); c.lineWidth = 1; c.strokeStyle = Theme.faint; c.lineJoin = "round"
            for (const line of [[85, 4, 128, 60, 128, 176, 85, 228, 42, 176, 42, 60, 85, 4], [42, 60, 70, 72, 108, 72, 128, 60], [70, 72, 70, 166], [108, 72, 108, 166],
                                [85, 4, 70, 72], [85, 4, 108, 72], [42, 176, 70, 166, 108, 166, 128, 176], [70, 166, 85, 228, 108, 166]]) {
                c.beginPath()
                for (let i = 0; i < line.length; i += 2) if (i) c.lineTo(line[i], line[i + 1]); else c.moveTo(line[i], line[i + 1])
                c.stroke()
            }
        }
    }
}
