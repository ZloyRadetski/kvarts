import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The day in large, and beside it the weekday over the month (see packages/widgets/clock for what a widget declares).
Item {
    id: root
    readonly property int cols: 14
    readonly property int rows: 4
    readonly property int minCols: 6
    readonly property int minRows: 2
    property var cfg: ({})
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property bool covered: false
    property date now: new Date()
    readonly property var loc: Qt.locale(I18n.lang)
    readonly property color ink: cfg.color || Theme.inkBright
    readonly property real air: Math.max(6, height * 0.16)
    Timer { interval: 60000; running: root.visible && !root.covered; repeat: true; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getDate() !== root.now.getDate()) root.now = d } }

    Row {
        anchors.centerIn: parent
        height: parent.height * 0.86
        spacing: root.air
        Figure {
            id: day
            width: Math.min(height * aspect, root.width * 0.4); height: parent.height
            text: String(root.now.getDate()).padStart(2, "0"); sample: "00"; color: root.ink; align: Qt.AlignRight
        }
        Rectangle { width: Math.max(2, root.height / 40); height: day.inkHeight; anchors.verticalCenter: parent.verticalCenter; color: Theme.red }
        Item {
            id: words
            width: Math.max(1, root.width - day.width - 2 * root.air - Math.max(2, root.height / 40) - 4); height: day.inkHeight
            anchors.verticalCenter: parent.verticalCenter
            Text {
                width: parent.width; height: parent.height * 0.6; verticalAlignment: Text.AlignTop
                text: root.loc.standaloneDayName(root.now.getDay()); color: root.ink
                font.family: Theme.fontUi; font.weight: Font.Bold; font.capitalization: Font.Capitalize
                font.pixelSize: Math.max(8, root.height * 0.36); minimumPixelSize: 8; fontSizeMode: Text.Fit
            }
            Text {
                anchors.bottom: parent.bottom
                width: parent.width; height: parent.height * 0.36; verticalAlignment: Text.AlignBottom
                text: root.loc.standaloneMonthName(root.now.getMonth()) + " " + root.now.getFullYear(); color: root.ink; opacity: 0.8
                font.family: Theme.fontMono; font.capitalization: Theme.caps; font.letterSpacing: Theme.track
                font.pixelSize: Math.max(8, root.height * 0.19); minimumPixelSize: 7; fontSizeMode: Text.Fit
            }
        }
    }
}
