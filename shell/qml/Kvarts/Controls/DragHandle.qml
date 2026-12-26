import QtQuick
import Kvarts 1.0

// A thin vertical grip that resizes something sideways: a column in a header, the gap between two panes.
//     DragHandle { value: root.sizeW; min: 56; max: 200; invert: true; onResized: v => root.sizeW = v }
// `value` is the current size; the handle never writes it, it only reports the new one through `resized`.
// `invert: true` when dragging to the left makes the thing bigger (a column that is pinned to the right edge).
Item {
    id: root
    property real value: 0
    property real min: 0
    property real max: 1e9
    property bool invert: false
    property bool line: false            // draw a thin line while hovered or dragged
    readonly property bool active: ma.pressed
    signal resized(real value)
    signal released()

    width: 8
    z: 50

    Rectangle {
        visible: root.line
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; bottom: parent.bottom }
        width: 2
        color: Theme.accent
        opacity: ma.pressed ? 1 : (ma.containsMouse ? 0.6 : 0)
        Behavior on opacity { NumberAnimation { duration: Anim.ms(120) } }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.SplitHCursor
        preventStealing: true
        property real startX: 0
        property real startValue: 0
        // window coordinates: the handle itself moves while it is dragged
        onPressed: mouse => { startX = mapToItem(null, mouse.x, 0).x; startValue = root.value }
        onPositionChanged: mouse => {
            if (!pressed) return
            const dx = mapToItem(null, mouse.x, 0).x - startX
            root.resized(Math.max(root.min, Math.min(root.max, startValue + (root.invert ? -dx : dx))))
        }
        onReleased: root.released()
    }
}
