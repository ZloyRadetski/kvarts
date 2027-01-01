import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// What is playing now, with its cover and the buttons.
Item {
    id: root
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    property bool covered: false
    readonly property bool preview: !!parent && parent.preview === true
    readonly property MediaWatch watch: MediaWatch { on: root.visible && !root.covered; sample: root.preview }
    readonly property var media: watch.media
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
        source: root.media.art; playing: root.media.playing && !root.covered; bars: !root.covered
    }
    Column {
        anchors { left: cover.right; right: parent.right; verticalCenter: parent.verticalCenter; margins: 10 }
        spacing: 4
        Text {
            width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
            text: root.media.active ? root.media.title : I18n.tr("Nothing is playing")
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold
        }
        Text {
            width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
            text: root.media.artist
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
        MediaButtons { media: root.media; size: 30; opacity: root.media.active ? 1 : 0.4 }
        TickScale {
            width: parent.width; height: 8; gap: 5
            visible: root.media.length > 0
            value: root.media.progress; marked: true
            MouseArea { anchors.fill: parent; anchors.margins: -5; enabled: root.media.canSeek; onClicked: m => root.media.seek((m.x - 5) / parent.width * root.media.length) }
        }
    }
}
