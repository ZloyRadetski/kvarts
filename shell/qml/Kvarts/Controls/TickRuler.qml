import QtQuick
import Kvarts 1.0

// A ruler with a mark: how loud, how bright, how far a track or a list has gone. The ticks up to the mark are lit.
//     TickRuler { width: 300; value: Audio.volume }
//     TickRuler { vertical: true; from: list.visibleArea.yPosition; value: from + list.visibleArea.heightRatio; marked: false }
// The ticks (TickScale) are painted once; a new value only moves the mark and the edge of the lit part, so it may be
// animated or dragged for nothing.
Item {
    id: root
    property real value: 0
    property real from: 0                    // where the lit part begins
    property bool vertical: false
    property bool marked: true
    property bool lively: false              // under the pointer: a larger mark
    property real gap: 6
    property int major: 5                    // every n-th tick is longer; 0 = all alike
    property real tick: 8                    // their length
    property color color: Theme.accent       // the lit ticks,
    property color track: Theme.plate        // the others
    property color markColor: Theme.inkBright
    readonly property real markWidth: 3
    implicitWidth: vertical ? 16 : 120
    implicitHeight: vertical ? 120 : 16

    Item {
        id: line
        // drawn lying down; a vertical one is turned as a whole
        width: root.vertical ? root.height : root.width
        height: root.vertical ? root.width : root.height
        transform: [Rotation { angle: root.vertical ? 90 : 0 }, Translate { x: root.vertical ? root.width : 0 }]
        readonly property real room: width - root.markWidth
        function at(v) { return room * Math.max(0, Math.min(1, v || 0)) }
        readonly property real base: Math.floor((height - root.tick) / 2)

        TickScale {
            id: rest
            x: 1; y: line.base; width: line.width - 2; height: root.tick
            thickness: 1; gap: root.gap; major: root.major; track: root.track
        }
        Item {
            readonly property real begin: root.from > 0 ? line.at(root.from) : 0
            x: begin; width: Math.max(0, line.at(root.value) + 1 - begin); height: parent.height; clip: true
            TickScale {
                x: rest.x - parent.x; y: rest.y; width: rest.width; height: rest.height
                thickness: 1; gap: root.gap; major: root.major; value: 1; color: root.color
            }
        }
        Rectangle {
            visible: root.marked
            property real tall: Math.min(line.height, root.tick + (root.lively ? 10 : 6))
            Behavior on tall { NumberAnimation { duration: Anim.fast } }
            x: Math.round(line.at(root.value)); width: root.markWidth
            y: Math.round((line.height - tall) / 2); height: tall
            color: root.markColor
        }
    }
}
