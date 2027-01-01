import QtQuick
import Kvarts 1.0
import "glide.js" as Memory

// The highlight on its way, from one place of the window to another: the edge in front arrives first and the one behind
// catches up. `Glide` and `Corners` make it; nothing else does.
Item {
    id: root
    property string slot: "pointer"      // "keys": the four corners of the keyboard focus, else a light
    property rect from
    property Item target: null
    property real radius: 0
    signal arrived()

    anchors.fill: parent
    z: 100000
    onTargetChanged: if (!target) destroy()      // nowhere to go any more
    // however it ends (also with its window), the memory must not keep what is no longer there
    Component.onDestruction: Memory.landed(slot, root)

    property real lead: 0
    property real trail: 0
    // read every frame: the target may be scrolled into view while the drop is on its way
    readonly property rect to: { lead; trail; return target ? target.mapToItem(parent, 0, 0, target.width, target.height) : from }
    readonly property bool eastward: to.x + to.width / 2 >= from.x + from.width / 2
    readonly property bool southward: to.y + to.height / 2 >= from.y + from.height / 2
    function mix(a, b, t) { return a + (b - a) * t }
    readonly property real x0: mix(from.x, to.x, eastward ? trail : lead)
    readonly property real x1: mix(from.x + from.width, to.x + to.width, eastward ? lead : trail)
    readonly property real y0: mix(from.y, to.y, southward ? trail : lead)
    readonly property real y1: mix(from.y + from.height, to.y + to.height, southward ? lead : trail)
    readonly property rect now: Qt.rect(x0, y0, x1 - x0, y1 - y0)

    NumberAnimation on lead { from: 0; to: 1; duration: Anim.change * 0.8; easing.type: Easing.OutCubic }
    NumberAnimation on trail {
        from: 0; to: 1; duration: Anim.change * 1.35; easing.type: Easing.OutCubic
        onFinished: { root.arrived(); root.destroy() }
    }

    Item {
        x: root.x0; y: root.y0; width: root.x1 - root.x0; height: root.y1 - root.y0
        // a light melts into the look of the button it has reached
        opacity: root.slot === "keys" ? 1 : 1 - Math.max(0, root.trail - 0.7) / 0.3
        Cut {
            anchors.fill: parent
            visible: root.slot !== "keys"
            size: root.radius
            fill: Qt.alpha(Theme.inkBright, 0.1)
            line: Qt.alpha(Theme.inkBright, 0.4); lineWidth: Theme.border
        }
        Corners { shown: root.slot === "keys"; gap: 0 }
    }
}
