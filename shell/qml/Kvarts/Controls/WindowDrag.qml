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
//
// The wallpaper's window holds many things: there `desktop` is set, `targetAt` says which one is under the pointer
// (`taken`), and `map` turns a place of the screen into one of this item, when it is drawn smaller than the screen.
Item {
    id: root
    property Item target: null
    property var targetAt: null              // (x, y) => the item there or null, instead of `target`
    property Item taken: null                // the one in the hand
    property var map: null                   // (x, y of the screen) => the point in this item
    property bool desktop: false             // the bindings used on the desktop, not on a layer window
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
    function local(x, y) { return map ? map(x, y) : Qt.point(x, y) }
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
                if (output === root.output) root.follow(root.local(x, y))
                root.serial = -1
                root.finished(root.resizing, x, y, output)
                return
            }
            if (act.startsWith("desktop-") !== root.desktop || !root.visible || output !== root.output || serial === root.ended) return
            const at = root.local(x, y)
            const t = root.targetAt ? root.targetAt(at.x, at.y) : root.target
            if (!t) return
            const p = t.mapFromItem(root, at.x, at.y)
            if (!t.contains(p)) return
            if (act === "close") { root.closing(); return }
            root.taken = t
            root.from = at
            root.resizing = act.endsWith("resize")
            root.goesLeft = p.x < t.width / 2
            root.goesTop = p.y < t.height / 2
            root.serial = serial
            root.started(root.resizing)
        }
    }
}
