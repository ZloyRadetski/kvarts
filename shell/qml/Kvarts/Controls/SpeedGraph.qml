import QtQuick
import Kvarts 1.0

// Minimalist real-time area sparkline in the Kvarts style (transfer speed, system load, etc.).
// `bare`: no plate and no readout of its own, a thin bar under every sample, the newest at the right edge.
Surface {
    id: root
    property var samples: []       // array of numeric values (e.g. bytes/sec)
    property int maxPoints: 60
    property real limit: 0         // the value at the upper edge; 0 = a little above the largest sample
    property bool paused: false
    property string speedLabel: ""
    property bool bare: false
    property color lineColor: paused ? Theme.gold : Theme.accent

    implicitWidth: 320
    implicitHeight: 68
    radius: Theme.rTile
    color: bare ? "transparent" : Theme.well
    border.width: bare ? 0 : Theme.border

    onSamplesChanged: canvas.requestPaint()
    onLineColorChanged: canvas.requestPaint()
    onWidthChanged: canvas.requestPaint()
    onHeightChanged: canvas.requestPaint()

    Canvas {
        id: canvas
        anchors { fill: parent; margins: 1 }

        onPaint: {
            const ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            if (width <= 2 || height <= 2) return

            // Subtle horizontal reference grid lines
            ctx.strokeStyle = Qt.rgba(Theme.line.r, Theme.line.g, Theme.line.b, 0.45)
            ctx.lineWidth = 1
            for (let g = 1; g <= 3 && !root.bare; g++) {
                const gy = Math.round((height * g) / 4) + 0.5
                ctx.beginPath()
                ctx.moveTo(0, gy)
                ctx.lineTo(width, gy)
                ctx.stroke()
            }

            const pts = root.samples || []
            if (pts.length === 0) return

            let maxVal = 0
            for (let i = 0; i < pts.length; i++) {
                if (pts[i] > maxVal) maxVal = pts[i]
            }
            if (maxVal <= 0) maxVal = 1
            // Leave headroom at top so peak doesn't hit the border
            const ceiling = root.limit > 0 ? root.limit : maxVal * 1.18

            const slots = Math.max(2, root.maxPoints)
            const stepX = width / (slots - 1)
            const count = Math.min(pts.length, slots)
            const startIdx = pts.length - count

            const padBottom = 2
            const usableH = Math.max(4, height - padBottom - 4)

            const first = root.bare ? slots - count : 0
            function xOf(i) { return (first + i) * stepX }
            function yOf(v) { return height - padBottom - Math.min(1, Math.max(0, v / ceiling)) * usableH }

            if (root.bare) {
                ctx.strokeStyle = Theme.plate
                for (let i = 0; i < slots; i++) {
                    const x = Math.min(width - 0.5, Math.floor(i * stepX) + 0.5)
                    ctx.beginPath(); ctx.moveTo(x, height); ctx.lineTo(x, i < first ? height - 2 : yOf(pts[startIdx + i - first])); ctx.stroke()
                }
            }

            // Area fill
            ctx.beginPath()
            ctx.moveTo(xOf(0), height)
            for (let i = 0; i < count; i++) {
                ctx.lineTo(xOf(i), yOf(pts[startIdx + i]))
            }
            ctx.lineTo(xOf(count - 1), height)
            ctx.closePath()
            const lc = root.lineColor
            const grad = ctx.createLinearGradient(0, 0, 0, height)
            grad.addColorStop(0, Qt.rgba(lc.r, lc.g, lc.b, 0.28))
            grad.addColorStop(1, Qt.rgba(lc.r, lc.g, lc.b, 0.04))
            ctx.fillStyle = grad
            if (!root.bare) ctx.fill()

            // Crisp top stroke
            ctx.beginPath()
            for (let i = 0; i < count; i++) {
                const px = xOf(i)
                const py = yOf(pts[startIdx + i])
                if (i === 0) ctx.moveTo(px, py)
                else ctx.lineTo(px, py)
            }
            ctx.strokeStyle = Qt.rgba(lc.r, lc.g, lc.b, 0.9)
            ctx.lineWidth = 1.5
            ctx.stroke()

            // Leading dot at current position
            if (count > 0 && !root.bare) {
                const lx = xOf(count - 1)
                const ly = yOf(pts[startIdx + count - 1])
                ctx.beginPath()
                ctx.arc(lx, ly, 2.5, 0, Math.PI * 2)
                ctx.fillStyle = lc
                ctx.fill()
            }
        }
    }

    // Current speed readout at top-right
    Cut { visible: !root.bare; anchors.fill: parent; hole: true; size: root.radius; fill: Theme.paper; line: root.border.color }
    Rectangle {
        visible: root.speedLabel !== "" && !root.bare
        anchors { top: parent.top; right: parent.right; margins: 6 }
        width: spTxt.implicitWidth + 12
        height: 20
        color: Qt.rgba(Theme.sheet.r, Theme.sheet.g, Theme.sheet.b, 0.85)

        Text {
            id: spTxt
            anchors.centerIn: parent
            text: root.speedLabel
            color: root.paused ? Theme.gold : Theme.inkBright
            font.family: Theme.fontMono
            font.pixelSize: Theme.fLabel
        }
    }
}
