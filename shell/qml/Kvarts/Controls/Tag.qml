import QtQuick
import Kvarts 1.0

// A small label in a cut frame: a state, a kind, a count.
//     Tag { text: "New" }   Tag { text: "On"; on: true }   Tag { text: "Error"; danger: true }
Surface {
    id: root
    property string text: ""
    property bool on: false
    property bool danger: false
    implicitWidth: t.implicitWidth + 14; implicitHeight: 18
    readonly property var look: on ? Style.tag.on : Style.tag
    radius: Theme.radius * Style.tag.radius
    color: look.fill
    border.color: danger && !on ? Theme.redBright : look.line
    skin: look
    ring: danger && !on
    Text {
        id: t; anchors.centerIn: parent; width: Math.min(implicitWidth, root.width - 14); elide: Text.ElideRight
        text: root.text; textFormat: Text.PlainText; color: root.danger && !root.on ? Theme.redBright : root.look.text
        font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: 1; font.capitalization: Theme.caps
    }
}
