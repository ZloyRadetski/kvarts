import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The time as rings of ticks: hours outside, then minutes, then seconds. A ring is painted only when its next tick lights.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 10
    readonly property int minCols: 6
    readonly property int minRows: 6
    property var cfg: ({})
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property bool covered: false
    property date now: new Date()
    readonly property bool seconds: cfg.seconds !== false
    readonly property color ink: cfg.color || Theme.inkBright
    readonly property real side: Math.min(width, height)
    Timer {
        interval: root.seconds ? 1000 : 5000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true
        onTriggered: root.now = new Date()
    }
    Item {
        anchors.centerIn: parent
        width: root.side; height: root.side
        Rectangle {
            visible: root.cfg.plate !== false
            anchors.fill: parent; radius: width / 2
            color: Qt.rgba(Theme.paper.r, Theme.paper.g, Theme.paper.b, 0.92)
            border.width: 1; border.color: Theme.line
        }
        component Ring: TickRing {
            property real inset: 0.05
            anchors { fill: parent; margins: root.side * inset }
            length: root.side * 0.055; thickness: Math.max(1, root.side / 110)
            color: root.ink
        }
        Ring { count: 24; major: 6; majorColor: Theme.faint; value: (root.now.getHours() + root.now.getMinutes() / 60) / 24; thickness: Math.max(2, root.side / 60) }
        Ring { inset: 0.15; count: 60; value: root.now.getMinutes() / 60 }
        Ring { visible: root.seconds; inset: 0.235; length: root.side * 0.03; count: 60; value: root.seconds ? root.now.getSeconds() / 60 : 0; marked: true; color: root.cfg.plate !== false ? Theme.dim : root.ink }
        Figure {
            anchors.centerIn: parent
            width: root.side * 0.36; height: root.side * 0.12
            text: Qt.formatTime(root.now, "HH:mm"); sample: "00:00"; align: Qt.AlignHCenter; color: root.ink
        }
    }
}
