import QtQuick
import Kvarts 1.0

// The service line at the edge of a window: where we are at the left, facts at the right.
//     MetaStrip { path: ["Settings", "Taskbar"]; facts: ["31 pages", "Kvarts 1.0"] }
Item {
    id: root
    property var path: []
    property var facts: []
    property bool lined: true           // a hairline under it; `lineTop` puts it above
    property bool lineTop: false
    signal walked(int index)            // a step of the path was clicked
    width: parent ? parent.width : 0
    implicitHeight: 28

    component Word: Text {
        color: Theme.faint; textFormat: Text.PlainText
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase
    }
    Row {
        x: Theme.s3; height: parent.height; spacing: Theme.s2
        width: root.width - x - right.width - 2 * Theme.s3; clip: true
        Repeater {
            model: root.path
            Row {
                id: step
                required property var modelData
                required property int index
                readonly property bool last: index === root.path.length - 1
                height: parent.height; spacing: Theme.s2
                Word { visible: step.index > 0; text: "/" }
                Word {
                    text: step.modelData; color: step.last || ma.containsMouse ? Theme.ink : Theme.faint
                    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; enabled: !step.last; onClicked: root.walked(step.index) }
                }
            }
        }
    }
    Row {
        id: right
        anchors { right: parent.right; rightMargin: Theme.s3 }
        height: parent.height; spacing: Theme.s3
        Repeater { model: root.facts; Word { required property var modelData; text: modelData } }
    }
    Rectangle { visible: root.lined; width: parent.width; height: 1; y: root.lineTop ? 0 : parent.height - 1; color: Theme.line }
}
