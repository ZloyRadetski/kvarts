import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A square for each day of the year: lit ones are gone, the red one is today.
Item {
    id: root
    readonly property int cols: 18
    readonly property int rows: 9
    readonly property int minCols: 9
    readonly property int minRows: 6
    readonly property bool front: true
    property bool covered: false
    property date now: new Date()
    readonly property int year: now.getFullYear()
    readonly property int total: Math.round((Date.UTC(year + 1, 0, 1) - Date.UTC(year, 0, 1)) / 86400000)
    readonly property int today: Math.round((Date.UTC(year, now.getMonth(), now.getDate()) - Date.UTC(year, 0, 1)) / 86400000)
    Timer { interval: 60000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getDate() !== root.now.getDate()) root.now = d } }

    WidgetCard { id: card; anchors.fill: parent; title: root.year; note: (root.today + 1) + "/" + root.total }
    Item {
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        CellGrid {
            anchors.verticalCenter: parent.verticalCenter
            x: (parent.width - usedWidth) / 2; width: parent.width; height: parent.height
            count: root.total; mark: root.today
            levels: new Array(root.today).fill(0.85)
        }
    }
}
