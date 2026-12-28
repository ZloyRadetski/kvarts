import QtQuick
import Kvarts 1.0

// A value 0..1 as a straight scale of ticks, the flat sister of TickRing. As many ticks as fit, `gap` apart, or one for each of `steps`.
Canvas {
    id: root
    readonly property real dpr: Screen.devicePixelRatio       // ticks stand on whole pixels
    property real value: 0
    property real gap: 6
    property int steps: 0
    property int major: 0                    // every n-th tick has the full height, the others 60 % of it; 0 = all full
    property real thickness: 2
    property bool marked: false              // the last lit tick is red
    property color color: Theme.accent
    property color track: Theme.line
    property color markColor: Theme.red
    readonly property int count: steps > 0 ? steps + 1 : Math.max(2, Math.floor((width - thickness) / gap) + 1)
    readonly property int lit: Math.round(Math.max(0, Math.min(1, value || 0)) * count)
    implicitHeight: 12

    onLitChanged: requestPaint()
    onCountChanged: requestPaint()
    onMajorChanged: requestPaint()
    onMarkedChanged: requestPaint()
    onColorChanged: requestPaint()
    onTrackChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    onDprChanged: requestPaint()
    onPaint: {
        const c = getContext("2d")
        c.reset()
        // spread over the whole width, so that the scale ends where the text above it does
        const step = (width - thickness) / (count - 1)
        const w = Math.max(1, Math.round(thickness * dpr)) / dpr
        for (let i = 0; i < count; i++) {
            const h = major > 0 && i % major !== 0 ? height * 0.6 : height
            c.fillStyle = marked && i === lit - 1 ? markColor : i < lit ? color : track
            c.fillRect(Math.round(i * step * dpr) / dpr, height - h, w, h)
        }
    }
}
