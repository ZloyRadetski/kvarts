import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The hours over the minutes, as large as the place allows, with the date running up the side.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 14
    readonly property int minCols: 5
    readonly property int minRows: 6
    property var cfg: ({})
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property bool covered: false
    property date now: new Date()
    readonly property color ink: cfg.color || Theme.inkBright
    readonly property string face: cfg.font || Theme.fontUi
    readonly property real strip: cfg.date === false ? 0 : Math.max(18, height * 0.08)
    function two(n) { return String(n).padStart(2, "0") }
    Timer { interval: 1000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getMinutes() !== root.now.getMinutes() || d.getHours() !== root.now.getHours()) root.now = d } }

    Figure {
        id: hours
        anchors { left: parent.left; top: parent.top }
        width: parent.width - root.strip; height: (parent.height - rule.height - 2 * rule.air) / 2
        text: root.two(root.now.getHours()); sample: "00"; color: root.ink; family: root.face
    }
    Rectangle {
        id: rule
        readonly property real air: root.height * 0.035
        y: hours.height + air
        width: hours.inkWidth; height: Math.max(2, root.height / 120); color: Theme.red
    }
    Figure {
        id: minutes
        anchors { left: parent.left; bottom: parent.bottom }
        width: hours.width; height: hours.height
        text: root.two(root.now.getMinutes()); sample: "00"; color: root.ink; family: root.face
    }
    Item {
        visible: root.strip > 0
        x: hours.inkWidth + root.strip * 0.35; width: root.strip; height: parent.height
        Text {
            anchors.centerIn: parent
            width: parent.height; rotation: -90
            horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: root.now.toLocaleDateString(Qt.locale(I18n.lang), "dddd  d MMMM")
            color: root.ink; font.family: Theme.fontMono; font.pixelSize: Math.max(9, root.strip * 0.5); minimumPixelSize: 6; fontSizeMode: Text.HorizontalFit
            font.capitalization: Font.AllUppercase; font.letterSpacing: Theme.track * 1.5
        }
    }
}
