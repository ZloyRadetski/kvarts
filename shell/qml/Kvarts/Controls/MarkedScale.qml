import QtQuick
import Kvarts 1.0

// A long scale of ticks, lit up to a value, with a small mark that hangs over it: a place in a track, a day in a year.
// Every `major`-th tick is longer. Drawn only; to let it be moved, make it the `face` of a LevelSlider.
//     MarkedScale { width: 400; steps: 52; major: 13; value: day / 365 }
Item {
    id: root
    property real value: 0
    property int steps: 66
    property int major: 11
    property bool marked: true
    property color color: Theme.inkBright
    property color track: Theme.plate
    implicitWidth: 300; implicitHeight: 34
    TickScale {
        id: rest
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 22; thickness: 1; steps: root.steps; major: root.major; track: root.track
    }
    // a new value only moves the edge
    Item {
        anchors { left: parent.left; bottom: parent.bottom }
        width: Math.max(0, Math.min(1, root.value)) * (parent.width - 1) + 1; height: rest.height; clip: true
        TickScale { width: rest.width; height: rest.height; thickness: 1; steps: root.steps; major: root.major; value: 1; color: root.color }
    }
    Canvas {
        id: mark
        visible: root.marked
        width: 10; height: 11
        x: Math.round(Math.max(0, Math.min(1, root.value)) * (parent.width - 1)) - 4.5
        readonly property color tone: root.color
        onToneChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset(); c.fillStyle = tone
            c.beginPath(); c.moveTo(0, 0); c.lineTo(10, 0); c.lineTo(10, 5); c.lineTo(5, 11); c.lineTo(0, 5); c.closePath(); c.fill()
        }
    }
}
