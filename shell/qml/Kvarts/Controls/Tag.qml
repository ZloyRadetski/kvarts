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
    radius: Theme.rTag
    color: on ? Theme.accent : "transparent"
    border.color: on ? Theme.accent : danger ? Theme.redBright : Theme.plate
    Text {
        id: t; anchors.centerIn: parent; width: Math.min(implicitWidth, root.width - 14); elide: Text.ElideRight
        text: root.text; textFormat: Text.PlainText; color: root.on ? Theme.paper : root.danger ? Theme.redBright : Theme.dim
        font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: 1; font.capitalization: Font.AllUppercase
    }
}
