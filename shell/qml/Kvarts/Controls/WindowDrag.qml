import QtQuick
import Kvarts

// Lets a card on a layer window be moved, resized and closed with the same mouse bindings as every other window
// (Settings > Shortcuts, "Move window" and so on). KWin takes those clicks and cannot move a layer window, so it only
// says what was asked for, and the card's owner does it. Put it in a window that covers the screen and stands still.
//
//     WindowDrag {
//         target: card; output: win.output
//         onMoved: (dx, dy) => ...            // since the start, as for the next two
//         onResized: (dx, dy, left, top) => ... // left, top: the edges that go along; the opposite ones stay
//         onStarted: resizing => ...; onFinished: (resizing, x, y, output) => ...   where the pointer was let go
//         onClosing: ...
//     }
Item {
    id: root
    property Item target: null
    property string output: ""
    readonly property bool active: serial >= 0
    property bool resizing: false
    signal started(bool resizing)
    signal moved(real dx, real dy)
    signal resized(real dx, real dy, bool left, bool top)
    signal finished(bool resizing, real x, real y, string output)
    signal closing()

    property int serial: -1
    property int ended: -1
    property point from
    property bool goesLeft: false
    property bool goesTop: false
    anchors.fill: parent

    function follow(p) {
        if (resizing) resized(p.x - from.x, p.y - from.y, goesLeft, goesTop)
        else moved(p.x - from.x, p.y - from.y)
    }
    HoverHandler {
        id: pointer
        parent: root.parent                 // the card lies above this item and would keep the hover to itself
        enabled: root.active
        cursorShape: !root.resizing ? Qt.ClosedHandCursor : root.goesLeft === root.goesTop ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
        onPointChanged: if (root.active && hovered) root.follow(point.position)
    }
    Connections {
        target: Windows
        function onSurface(serial, act, x, y, output) {
            if (act === "end") {
                root.ended = serial
                if (serial !== root.serial) return
                if (output === root.output) root.follow(Qt.point(x, y))
                root.serial = -1
                root.finished(root.resizing, x, y, output)
                return
            }
            const t = root.target
            if (!t || !root.visible || output !== root.output || serial === root.ended) return
            const p = t.mapFromItem(root, x, y)
            if (!t.contains(p)) return
            if (act === "close") { root.closing(); return }
            root.from = Qt.point(x, y)
            root.resizing = act === "resize"
            root.goesLeft = p.x < t.width / 2
            root.goesTop = p.y < t.height / 2
            root.serial = serial
            root.started(root.resizing)
        }
    }
}
