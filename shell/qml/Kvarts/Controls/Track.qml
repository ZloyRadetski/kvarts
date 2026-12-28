import QtQuick
import Kvarts 1.0

// A solid track with the part from `begin` to `end` (pixels) filled: what a slider without ticks and a progress bar are
// drawn with. `next` beyond `end`: the rest begins only there and a gap lies between the two; `inner` is then how round
// the ends are that look at the gap. `round`: the ends are round, also where the theme cuts corners.
Item {
    id: root
    property real tall: 4
    property real begin: 0
    property real end: 0
    property color color: Theme.accent
    property color track: Theme.line
    property bool round: false
    property real next: 0
    property real inner: rest.half
    readonly property bool split: next > end
    implicitHeight: tall

    Rectangle {
        id: rest
        readonly property real half: root.round ? height / 2 : 0
        x: root.split ? Math.min(root.next, parent.width) : 0
        width: parent.width - x; height: Math.min(root.tall, parent.height)
        y: Math.round((parent.height - height) / 2)
        radius: Math.min(half, width / 2)
        topLeftRadius: root.split ? Math.min(root.inner, radius) : radius
        bottomLeftRadius: topLeftRadius
        color: root.track
    }
    Rectangle {
        x: Math.max(0, root.begin); y: rest.y; height: rest.height
        width: Math.max(0, Math.min(parent.width, root.end) - x)
        radius: Math.min(rest.half, root.split ? width / 2 : rest.half)
        topRightRadius: root.split ? Math.min(root.inner, radius) : radius
        bottomRightRadius: topRightRadius
        color: root.color
    }
}
