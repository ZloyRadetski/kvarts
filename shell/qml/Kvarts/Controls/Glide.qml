import QtQuick
import Kvarts 1.0
import "glide.js" as Memory

// The highlight that goes from button to button. Put it into a control and say when the pointer is on it (or the cursor
// of a list that keeps its own): coming from a neighbour, a drop of light runs over from there.
//     Glide { on: ma.containsMouse; radius: root.radius }
// The control keeps its own look for "under the pointer"; this is only the way there. The keyboard focus needs nothing:
// `Corners` run over by themselves. Settings → Animations → Highlight runs between buttons switches both off.
Item {
    id: root
    property bool on: false
    property real radius: Theme.rCtl
    property real reach: Theme.s5        // the widest gap it crosses
    anchors.fill: parent
    readonly property bool live: Anim.change > 0 && !Anim.less && Config.get("anim.flow", true)

    onOnChanged: on ? arrive() : Memory.leave("pointer", root)
    Component.onDestruction: Memory.gone("pointer", root)

    function arrive() {
        const from = Memory.arrive("pointer", root, reach)
        if (!from || !live) return
        const drop = Qt.createComponent("GlideDrop.qml").createObject(from.top, { from: from.rect, target: root, radius: radius })
        if (drop) Memory.fly("pointer", drop)
    }
}
