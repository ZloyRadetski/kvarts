import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A watch face. The hands are plain rectangles turned about the middle, so a second costs next to nothing.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 10
    readonly property int minCols: 5
    readonly property int minRows: 5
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
        TickRing {
            anchors { fill: parent; margins: root.side * 0.05 }
            count: 60; major: 5; length: root.side * 0.03; thickness: Math.max(1, root.side / 130)
            track: Theme.faint; majorColor: root.ink
        }
        Repeater {
            model: root.cfg.numerals === false ? [] : [12, 3, 6, 9]
            Text {
                required property int modelData
                readonly property real a: modelData * Math.PI / 6
                x: parent.width / 2 + Math.sin(a) * root.side * 0.33 - width / 2
                y: parent.height / 2 - Math.cos(a) * root.side * 0.33 - height / 2
                text: modelData
                color: root.ink; font.family: Theme.fontUi; font.weight: Font.Bold; font.pixelSize: Math.max(8, root.side * 0.09)
            }
        }
        Text {
            visible: root.cfg.date !== false
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.verticalCenter; topMargin: root.side * 0.1 }
            text: root.now.toLocaleDateString(Qt.locale(I18n.lang), "ddd d")
            color: root.cfg.plate !== false ? Theme.dim : root.ink; font.family: Theme.fontMono; font.pixelSize: Math.max(8, root.side * 0.045)
            font.capitalization: Font.AllUppercase
        }
        component Hand: Rectangle {
            property real turn: 0                // 0..1 of the circle
            property real reach: 0.3             // of the side
            property real tail: 0.05
            x: (parent.width - width) / 2; y: parent.height / 2 - reach * root.side
            height: (reach + tail) * root.side
            transformOrigin: Item.Top
            antialiasing: true
            transform: Rotation { origin.x: width / 2; origin.y: reach * root.side; angle: turn * 360 }
        }
        Hand { width: root.side * 0.03; reach: 0.23; color: root.ink; turn: ((root.now.getHours() % 12) + root.now.getMinutes() / 60) / 12 }
        Hand { width: root.side * 0.018; reach: 0.36; color: root.ink; turn: (root.now.getMinutes() + root.now.getSeconds() / 60) / 60 }
        Hand { visible: root.seconds; width: Math.max(1, root.side * 0.007); reach: 0.4; tail: 0.09; color: Theme.red; turn: root.now.getSeconds() / 60 }
        Rectangle { anchors.centerIn: parent; width: root.side * 0.05; height: width; radius: width / 2; color: root.seconds ? Theme.red : root.ink }
    }
}
