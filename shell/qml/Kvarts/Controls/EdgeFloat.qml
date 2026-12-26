import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// Something small that floats at an edge of the screen, above everything: the user drags it along the edge or to another
// one, and it glides to its place there. It keeps clear of the panels.
//     EdgeFloat {
//         screen: win.screen; shown: job.runs
//         edge: Config.get("my.edge", "top"); at: Config.get("my.at", 0.5)     // 0..1 along the edge
//         onPlaced: (edge, at) => { Config.set("my.edge", edge); Config.set("my.at", at) }
//         room: Qt.size(300, 40)                                              // the largest the delegate gets
//         delegate: Surface { implicitWidth: 120; implicitHeight: 36 }
//     }
// The delegate is made a second time while it is dragged: its state belongs outside it. Its buttons work as usual, a drag
// can start on them too.
//
// The window at rest is a strip along the edge that takes no clicks beside the delegate. It stays where it is during a
// drag, so the pointer is always measured from the same place; what is seen moving is drawn in a window over the screen,
// which exists only that long.
Scope {
    id: root
    property var screen: null
    property bool shown: false
    property string edge: "top"            // top | bottom | left | right
    property real at: 0.5
    property size room: Qt.size(300, 40)
    property real gap: Theme.s2
    property string scope: "on-screen-display"
    property string event: "osd"
    property Component delegate
    readonly property bool hovered: hover.hovered || moving
    readonly property bool moving: phase !== "rest"
    signal placed(string edge, real at)

    // rest → drag (follows the pointer) → glide (to its new place) → settle (the strip has moved, both show the same)
    property string phase: "rest"
    property point grab: Qt.point(0, 0)
    property point pointer: Qt.point(0, 0)
    readonly property bool flat: edge === "top" || edge === "bottom"

    function spot(edge, at, W, H, w, h) {
        const x = edge === "left" ? gap : edge === "right" ? W - w - gap : at * (W - w)
        const y = edge === "top" ? gap : edge === "bottom" ? H - h - gap : at * (H - h)
        return Qt.point(Math.round(x), Math.round(y))
    }
    onShownChanged: if (!shown) { glide.stop(); settle.stop(); phase = "rest" }

    PanelWindow {
        id: strip
        screen: root.screen
        visible: root.screen !== null && fx.active
        anchors { top: root.edge !== "bottom"; bottom: root.edge !== "top"; left: root.edge !== "right"; right: root.edge !== "left" }
        exclusiveZone: 0
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: root.scope
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: "transparent"
        implicitWidth: root.room.width + 2 * root.gap
        implicitHeight: root.room.height + 2 * root.gap
        mask: Region { item: card }

        Item {
            id: card
            readonly property point place: root.spot(root.edge, root.at, strip.width, strip.height, width, height)
            x: place.x; y: place.y
            width: here.width; height: here.height
            opacity: over.ready ? 0 : 1
            Item {
                id: body
                anchors.fill: parent
                Loader { id: here; sourceComponent: root.delegate }
            }
            HoverHandler { id: hover }
            DragHandler {
                target: null
                cursorShape: active ? Qt.ClosedHandCursor : Qt.ArrowCursor
                onActiveChanged: {
                    if (active) {
                        glide.stop(); settle.stop()
                        const p = centroid.scenePressPosition
                        root.grab = Qt.point(p.x - card.x, p.y - card.y)
                        root.pointer = centroid.scenePosition
                        root.phase = "drag"
                    } else if (root.phase === "drag") over.drop()
                }
                onCentroidChanged: if (active) root.pointer = centroid.scenePosition
            }
        }
        Fx { id: fx; target: body; shown: root.shown; event: root.event; edge: root.edge }
    }

    PanelWindow {
        id: over
        property bool ready: false          // it has drawn, the strip may hide its own
        property real toX: 0
        property real toY: 0
        property string newEdge: ""
        property real newAt: 0.5
        screen: root.screen
        visible: root.moving
        onVisibleChanged: if (!visible) ready = false
        onBackingWindowVisibleChanged: if (backingWindowVisible) drawn.restart()
        Timer { id: drawn; interval: 40; onTriggered: over.ready = root.moving }
        anchors { top: true; bottom: true; left: true; right: true }
        exclusiveZone: 0
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: root.scope
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: "transparent"
        mask: Region {}

        function drop() {
            // let go before the window came up: nothing was seen moving
            if (!ready) { root.phase = "rest"; return }
            const w = copy.width, h = copy.height, cx = copy.x + w / 2, cy = copy.y + h / 2
            const far = { top: cy, bottom: height - cy, left: cx, right: width - cx }
            newEdge = Object.keys(far).reduce((a, b) => far[b] < far[a] ? b : a)
            const along = newEdge === "top" || newEdge === "bottom" ? copy.x / Math.max(1, width - w) : copy.y / Math.max(1, height - h)
            // the middle is easy to hit
            newAt = Math.abs(along - 0.5) < 0.03 ? 0.5 : Math.round(Math.max(0, Math.min(1, along)) * 1000) / 1000
            const to = root.spot(newEdge, newAt, width, height, w, h)
            copy.gx = copy.x; copy.gy = copy.y
            toX = to.x; toY = to.y
            root.phase = "glide"
            glide.start()
        }
        ParallelAnimation {
            id: glide
            NumberAnimation { target: copy; property: "gx"; to: over.toX; duration: Anim.change; easing.type: Easing.OutCubic }
            NumberAnimation { target: copy; property: "gy"; to: over.toY; duration: Anim.change; easing.type: Easing.OutCubic }
            onFinished: { root.phase = "settle"; root.placed(over.newEdge, over.newAt); settle.start() }
        }
        Timer { id: settle; interval: 250; onTriggered: root.phase = "rest" }

        Item {
            id: copy
            property real gx: 0
            property real gy: 0
            // from the strip to the whole screen: they share the edge the strip is on
            readonly property real dx: root.edge === "right" ? over.width - strip.width : 0
            readonly property real dy: root.edge === "bottom" ? over.height - strip.height : 0
            readonly property bool held: root.phase === "drag"
            x: held ? Math.max(0, Math.min(over.width - width, root.pointer.x - root.grab.x + dx)) : gx
            y: held ? Math.max(0, Math.min(over.height - height, root.pointer.y - root.grab.y + dy)) : gy
            width: there.width; height: there.height
            Loader { id: there; active: root.moving; sourceComponent: root.delegate }
        }
    }
}
