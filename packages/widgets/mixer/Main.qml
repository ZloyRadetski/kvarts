import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The volume of every program that plays, under the volume of the whole system. An icon mutes.
Item {
    id: root
    readonly property int cols: 13
    readonly property int rows: 11
    readonly property int minCols: 9
    readonly property int minRows: 6
    readonly property bool front: true
    readonly property bool freeResize: true

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Mixer"); note: Audio.streams.length || "" }
    Flickable {
        id: flick
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        contentHeight: rows.height
        Column {
            id: rows
            width: flick.width; spacing: 8
            LevelRow { visible: Audio.available; text: I18n.tr("System"); icon: Audio.icon; value: Audio.volume; dim: Audio.muted; onMoved: v => Audio.setVolume(v); onIconClicked: Audio.toggleMute() }
            Repeater {
                model: Audio.streams.length            // by number: a new list must not take the slider from under the hand
                LevelRow {
                    required property int index
                    readonly property var stream: Audio.streams[index] || ({ id: 0, name: "", icon: "", volume: 0, muted: false })
                    text: stream.name; app: stream.icon || ""; icon: "audio-x-generic-symbolic"; value: stream.volume; dim: stream.muted
                    onMoved: v => Audio.setStreamVolume(stream.id, v)
                    onIconClicked: Audio.toggleStreamMute(stream.id)
                }
            }
            Text {
                visible: Audio.streams.length === 0
                width: parent.width; topPadding: 8; horizontalAlignment: Text.AlignHCenter
                text: I18n.tr("Nothing is playing"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
            }
        }
    }
}
