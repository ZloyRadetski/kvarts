import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// What is playing now, with its cover and the buttons.
Item {
    id: root
    readonly property MediaWatch watch: MediaWatch { on: root.visible }
    readonly property int cols: 16
    readonly property int rows: 5
    readonly property int minCols: 12
    readonly property int minRows: 5
    readonly property bool front: true
    readonly property bool freeResize: true

    WidgetCard { anchors.fill: parent }

    CoverArt {
        id: cover
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 10 }
        width: height
        source: Media.art; playing: Media.playing; bars: true
    }
    Column {
        anchors { left: cover.right; right: parent.right; verticalCenter: parent.verticalCenter; margins: 10 }
        spacing: 4
        Text {
            width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
            text: Media.active ? Media.title : I18n.tr("Nothing is playing")
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold
        }
        Text {
            width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
            text: Media.artist
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
        MediaButtons { size: 30; opacity: Media.active ? 1 : 0.4 }
        TickScale {
            width: parent.width; height: 8; gap: 5
            visible: Media.length > 0
            value: Media.progress; marked: true
            MouseArea { anchors.fill: parent; anchors.margins: -5; enabled: Media.canSeek; onClicked: m => Media.seek((m.x - 5) / parent.width * Media.length) }
        }
    }
}
