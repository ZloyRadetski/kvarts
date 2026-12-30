import QtQuick
import Kvarts 1.0
import "glide.js" as Memory

// Four corner brackets around something: the keyboard focus, a picture, a chosen part of the screen.
//     Corners { shown: root.activeFocus }              // around the parent, `gap` px outside it
//     Corners { gap: -8; arm: 14; color: Theme.dim }   // inside it
// Corners that leave one thing and show on another at once (the focus moving) run over there (`Glide` is the pointer's).
Item {
    id: root
    property bool shown: true
    property real gap: 3
    property real arm: 7
    property real thick: 1
    property color color: Theme.inkBright
    anchors { fill: parent; margins: -gap }

    property bool ready: false           // corners that are there from the start have not come from anywhere
    property bool running: false
    Component.onCompleted: ready = true
    Component.onDestruction: Memory.gone("keys", root)
    onShownChanged: {
        if (!ready) return
        running = false
        if (!shown) { Memory.leave("keys", root); return }
        const from = Memory.arrive("keys", root, Infinity)
        if (!from || Anim.change <= 0 || Anim.less || !Config.get("anim.flow", true)) return
        const drop = Qt.createComponent("GlideDrop.qml").createObject(from.top, { slot: "keys", from: from.rect, target: root })
        if (!drop) return
        running = true
        drop.arrived.connect(() => root.running = false)
        Memory.fly("keys", drop)
    }
    Loader {
        anchors.fill: parent
        opacity: root.running ? 0 : 1
        active: root.shown && root.visible
        sourceComponent: Item {
            Repeater {
                model: 4
                Item {
                    id: c
                    required property int index
                    readonly property bool far: index % 2 === 1
                    readonly property bool low: index > 1
                    x: far ? parent.width - width : 0; y: low ? parent.height - height : 0
                    width: Math.min(root.arm, parent.width / 3); height: Math.min(root.arm, parent.height / 3)
                    Rectangle { width: parent.width; height: root.thick; y: c.low ? parent.height - height : 0; color: root.color }
                    Rectangle { height: parent.height; width: root.thick; x: c.far ? parent.width - width : 0; color: root.color }
                }
            }
        }
    }
}
