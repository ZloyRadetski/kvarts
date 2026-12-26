import QtQuick
import Kvarts 1.0

// What something is made of: a bar in parts, as long as their shares, with a word and a number under each.
//     ShareBar { parts: [{ id: "image", text: "Pictures", note: "71 MB", value: 71 }, …]; current: kind
//                onPicked: id => kind = kind === id ? "" : id }
// `slim`: the word and the number on one line, for a low head. The chosen part is bright; a part too small to carry its words is still as wide as `least`.
Item {
    id: root
    property var parts: []
    property string current: ""
    property real least: 92
    property bool slim: false
    signal picked(string id)
    implicitWidth: 460; implicitHeight: slim ? 32 : 52
    readonly property real sum: Math.max(1e-9, parts.reduce((a, p) => a + p.value, 0))
    readonly property real room: Math.max(0, width - row.spacing * (parts.length - 1) - least * parts.length)
    Row {
        id: row
        spacing: 3
        Repeater {
            model: root.parts
            Item {
                id: part
                required property var modelData
                readonly property bool on: root.current === modelData.id
                width: Math.floor(root.least + root.room * modelData.value / root.sum); height: root.height
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: modelData.text + (modelData.note ? ", " + modelData.note : "")
                Accessible.checkable: true
                Accessible.checked: on
                Accessible.onPressAction: root.picked(modelData.id)
                Keys.onSpacePressed: root.picked(modelData.id)
                Keys.onReturnPressed: root.picked(modelData.id)
                Rectangle {
                    y: root.slim ? 3 : 6; width: parent.width; height: root.slim ? 6 : 8
                    color: part.on ? Theme.inkBright : ma.containsMouse ? Theme.faint : Theme.plate
                    Behavior on color { ColorAnimation { duration: Anim.fast } }
                }
                Text {
                    id: word
                    y: root.slim ? 13 : 18; width: Math.min(implicitWidth, parent.width); elide: Text.ElideRight
                    text: part.modelData.text; color: part.on || ma.containsMouse ? Theme.inkBright : Theme.dim
                    font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                }
                Text {
                    x: root.slim ? word.width + 6 : 0; y: root.slim ? 13 : word.y + word.height + 1
                    width: Math.max(0, parent.width - x); elide: Text.ElideRight
                    text: part.modelData.note || ""; color: Theme.faint
                    font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                }
                Corners { shown: part.activeFocus }
                MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: root.picked(part.modelData.id) }
            }
        }
    }
}
