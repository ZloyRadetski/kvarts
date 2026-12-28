import QtQuick
import Kvarts 1.0

// What can be done with the file of a notification, as a row of icons; the name of the one under the pointer is
// written beside them. `Notifications.acts(note)` decides which there are.
//     NoteActs { note: slot.n; opacity: hover.hovered ? 1 : 0 }
Surface {
    material: "menu"
    id: root
    property var note: ({})
    readonly property var acts: Notifications.acts(note)
    property string hint: ""
    signal acted(string what)
    visible: opacity > 0 && acts.length > 0
    width: row.implicitWidth + 6; height: 32; radius: Theme.rCtl
    Behavior on opacity { NumberAnimation { duration: Anim.fast } }

    // it lies over a card that has its own click
    MouseArea { anchors.fill: parent; hoverEnabled: true }
    Row {
        id: row
        anchors.centerIn: parent
        Text {
            visible: root.hint !== ""
            anchors.verticalCenter: parent.verticalCenter
            leftPadding: 8; rightPadding: 6
            text: root.hint; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
        Repeater {
            model: root.acts
            delegate: Cut {
                id: b
                required property var modelData
                width: 28; height: 26; size: Theme.rTag
                fill: hit.pressed ? Style.quiet.press.fill : hit.hovered || hit.activeFocus ? Style.quiet.hover.fill : Style.quiet.fill
                readonly property bool pointed: hit.hovered || hit.activeFocus
                onPointedChanged: {
                    if (pointed) root.hint = modelData.label
                    else if (root.hint === modelData.label) root.hint = ""
                }
                Icon { anchors.centerIn: parent; name: b.modelData.icon; size: 16
                       color: b.modelData.what === "trash" && b.pointed ? Theme.redBright : Theme.ink }
                Press { down: hit.pressed; amount: 0.88 }
                HitArea {
                    id: hit; anchors.fill: parent; name: b.modelData.label
                    onClicked: { Notifications.files(root.note.id, b.modelData.what); root.acted(b.modelData.what) }
                }
            }
        }
    }
}
