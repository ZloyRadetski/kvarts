import QtQuick
import Kvarts

// The edges and corners of a thing that is resized by dragging them, each with its pointer shape. It fills its parent
// and only says which edges were taken and how far the pointer went: the owner does the resizing.
//
//     ResizeGrips { onGrabbed: edges => win.startSystemResize(edges) }     // a window: KWin does the rest
//     ResizeGrips {                                                       // anything else
//         space: desk
//         onGrabbed: edges => ...              // Qt.LeftEdge | Qt.TopEdge …
//         onDragged: (dx, dy, modifiers) => ...   // since the grab, in `space`
//         onReleased: ...
//     }
Item {
    id: root
    property real side: 6            // how deep the zone of a side is
    property real corner: 14         // the zone of a corner
    property real outside: 0         // how far the zones reach out of the parent
    property real mark: 0            // the size of the squares shown at the corners and sides; 0: none
    property Item space: null        // what the distances are counted in; null: the window
    property int held: 0             // the edges in the hand, 0: none
    signal grabbed(int edges)
    signal dragged(real dx, real dy, int modifiers)
    signal released()

    anchors.fill: parent
    anchors.margins: -outside

    // of a small thing the zones are smaller, so that its middle stays
    readonly property real zoneCorner: Math.min(corner, width / 3, height / 3)
    readonly property real zoneSide: Math.min(side, zoneCorner)

    component Grip: MouseArea {
        property int edges: 0
        property point from
        readonly property bool across: (edges & (Qt.LeftEdge | Qt.RightEdge)) !== 0
        readonly property bool along: (edges & (Qt.TopEdge | Qt.BottomEdge)) !== 0
        x: edges & Qt.LeftEdge ? 0 : edges & Qt.RightEdge ? root.width - width : root.zoneCorner
        y: edges & Qt.TopEdge ? 0 : edges & Qt.BottomEdge ? root.height - height : root.zoneCorner
        width: across && along ? root.zoneCorner : across ? root.zoneSide : root.width - 2 * root.zoneCorner
        height: across && along ? root.zoneCorner : along ? root.zoneSide : root.height - 2 * root.zoneCorner
        cursorShape: !along ? Qt.SizeHorCursor : !across ? Qt.SizeVerCursor
            : !(edges & Qt.LeftEdge) === !(edges & Qt.TopEdge) ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
        preventStealing: true
        // the right button is taken too while held: a menu opened under the drag would never give it back
        acceptedButtons: pressed ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
        onPressed: m => {
            if (m.button !== Qt.LeftButton) return
            from = mapToItem(root.space, m.x, m.y)
            root.held = edges
            root.grabbed(edges)
        }
        onPositionChanged: m => {
            if (!root.held) return
            const p = mapToItem(root.space, m.x, m.y)
            root.dragged(p.x - from.x, p.y - from.y, m.modifiers)
        }
        onReleased: m => { if (m.button === Qt.LeftButton) root.letGo() }
        onCanceled: root.letGo()
    }
    function letGo() { if (held) { held = 0; released() } }

    Grip { edges: Qt.LeftEdge }
    Grip { edges: Qt.RightEdge }
    Grip { edges: Qt.TopEdge }
    Grip { edges: Qt.BottomEdge }
    Grip { edges: Qt.LeftEdge | Qt.TopEdge }
    Grip { edges: Qt.RightEdge | Qt.TopEdge }
    Grip { edges: Qt.LeftEdge | Qt.BottomEdge }
    Grip { edges: Qt.RightEdge | Qt.BottomEdge }

    Repeater {
        model: root.mark > 0 ? [[0, 0], [0.5, 0], [1, 0], [0, 0.5], [1, 0.5], [0, 1], [0.5, 1], [1, 1]] : []
        Cut {
            required property var modelData
            x: root.outside + modelData[0] * (root.width - 2 * root.outside) - width / 2
            y: root.outside + modelData[1] * (root.height - 2 * root.outside) - height / 2
            width: root.mark; height: width; size: 0
            fill: Theme.accent; line: Theme.paper; lineWidth: width / 6
        }
    }
}
