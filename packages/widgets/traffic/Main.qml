import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Both ways of the network over the last two minutes.
Item {
    id: root
    readonly property int cols: 14
    readonly property int rows: 8
    readonly property int minCols: 10
    readonly property int minRows: 6
    readonly property bool front: true
    property bool covered: false
    Component.onCompleted: SystemLoad.watch()
    Component.onDestruction: SystemLoad.unwatch()

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Network") }
    component Way: Item {
        id: way
        property string arrow
        property string name
        property real speed
        property var history
        property color line: Theme.accent
        Text {
            id: label
            text: way.arrow + " " + way.name; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
        Text {
            id: value
            anchors { top: label.bottom; topMargin: 2 }
            width: parent.width; elide: Text.ElideRight
            text: SystemLoad.speed(way.speed); color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fTitle
        }
        SpeedGraph {
            anchors { left: parent.left; right: parent.right; top: value.bottom; bottom: parent.bottom; topMargin: 8 }
            samples: root.covered ? [] : way.history; lineColor: way.line
        }
    }
    Row {
        id: both
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        spacing: 16
        Way { width: (both.width - 16) / 2; height: both.height; arrow: "↓"; name: I18n.tr("Download"); speed: SystemLoad.down; history: SystemLoad.downHistory }
        Way { width: (both.width - 16) / 2; height: both.height; arrow: "↑"; name: I18n.tr("Upload"); speed: SystemLoad.up; history: SystemLoad.upHistory; line: Theme.red }
    }
}
