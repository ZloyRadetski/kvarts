import QtQuick
import Kvarts 1.0

// Four corner brackets around something: the keyboard focus, a picture, a chosen part of the screen.
//     Corners { shown: root.activeFocus }              // around the parent, `gap` px outside it
//     Corners { gap: -8; arm: 14; color: Theme.dim }   // inside it
Item {
    id: root
    property bool shown: true
    property real gap: 3
    property real arm: 7
    property real thick: 1
    property color color: Theme.inkBright
    anchors { fill: parent; margins: -gap }
    Loader {
        anchors.fill: parent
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
