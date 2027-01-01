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
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property bool seen: visible && !covered && !preview
    property bool watching: false
    function sync() {
        if (seen && !watching) { watching = true; SystemLoad.watch() }
        else if (!seen && watching) { watching = false; SystemLoad.unwatch() }
    }
    onSeenChanged: sync()
    readonly property var load: preview ? ({ down: 4.2e6, up: 6.1e5,
        downHistory: Array.from({ length: 60 }, (_, i) => 3e6 + 1.8e6 * Math.sin(i / 5) + 8e5 * Math.sin(i / 1.7)),
        upHistory: Array.from({ length: 60 }, (_, i) => 5e5 + 2.5e5 * Math.sin(i / 7) + 1.5e5 * Math.sin(i / 2.3)) }) : SystemLoad
    Component.onCompleted: sync()
    Component.onDestruction: if (watching) SystemLoad.unwatch()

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
        Way { width: (both.width - 16) / 2; height: both.height; arrow: "↓"; name: I18n.tr("Download"); speed: root.load.down; history: root.load.downHistory }
        Way { width: (both.width - 16) / 2; height: both.height; arrow: "↑"; name: I18n.tr("Upload"); speed: root.load.up; history: root.load.upHistory; line: Theme.red }
    }
}
