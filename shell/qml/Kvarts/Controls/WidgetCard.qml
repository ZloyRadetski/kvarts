import QtQuick
import Kvarts 1.0

// The sheet under a desktop widget one can click and type in. A left click on it does not reach the desktop.
// With a `title` it has the head every widget shares (a section label, `note` at its far end); what the widget shows goes
// under it:
//     WidgetCard { id: card; anchors.fill: parent; title: "Year"; note: "97%" }
//     Item { anchors { fill: parent; margins: card.pad; topMargin: card.bodyY } }
Surface {
    id: root
    property string title: ""
    property string note: ""
    property color noteColor: Theme.ink
    readonly property int pad: 16
    readonly property int bodyY: title ? 44 : pad
    color: Qt.rgba(Theme.paper.r, Theme.paper.g, Theme.paper.b, 0.92)
    radius: Theme.radius
    MouseArea { anchors.fill: parent; onPressed: forceActiveFocus() }
    SectionLabel {
        visible: root.title !== ""
        x: root.pad; y: 12; width: root.width - 2 * root.pad
        text: root.title; note: root.note; noteColor: root.noteColor
    }
}
