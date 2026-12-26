import QtQuick
import Kvarts 1.0

// A value 0..1 as a ring of ticks, like the scale of a watch. It is painted again only when another tick lights up.
//     TickRing { width: 200; height: 200; value: 0.4 }
//     TickRing { count: 60; major: 5; majorColor: Theme.inkBright }     // a clock face
Canvas {
    id: root
    property real value: 0
    property int count: 60
    property int major: 0                    // every n-th tick is longer; 0 = none
    property real from: -90                  // degrees, 0 = to the right
    property real sweep: 360
    property real length: Math.max(4, Math.min(width, height) * 0.06)
    property real thickness: 2
    property bool marked: false              // the last lit tick is red: "now"
    property color color: Theme.accent
    property color track: Theme.line
    property color majorColor: track
    property color markColor: Theme.red
    readonly property int lit: Math.round(Math.max(0, Math.min(1, value || 0)) * count)

    onLitChanged: requestPaint()
    onCountChanged: requestPaint()
    onMajorChanged: requestPaint()
    onLengthChanged: requestPaint()
    onThicknessChanged: requestPaint()
    onMarkedChanged: requestPaint()
    onColorChanged: requestPaint()
    onTrackChanged: requestPaint()
    onMajorColorChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    onPaint: {
        const c = getContext("2d")
        c.reset()
        const r = Math.min(width, height) / 2 - 1
        if (r <= length || count < 1) return
        c.translate(width / 2, height / 2)
        c.lineWidth = thickness
        const parts = Math.abs(sweep) >= 360 ? count : Math.max(1, count - 1)
        for (let i = 0; i < count; i++) {
            const a = (from + sweep * i / parts) * Math.PI / 180
            const big = major > 0 && i % major === 0
            const inner = r - (big ? length * 1.6 : length)
            c.strokeStyle = marked && i === lit - 1 ? markColor : i < lit ? color : big ? majorColor : track
            c.beginPath()
            c.moveTo(Math.cos(a) * inner, Math.sin(a) * inner)
            c.lineTo(Math.cos(a) * r, Math.sin(a) * r)
            c.stroke()
        }
    }
}
