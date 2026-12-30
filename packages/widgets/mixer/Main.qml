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
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property var audio: preview ? ({ available: true, icon: "audio-volume-high-symbolic", volume: 0.65, muted: false, streams: [
        { id: 1, name: I18n.tr("Music"), icon: "", volume: 0.8, muted: false }, { id: 2, name: I18n.tr("Browser"), icon: "", volume: 0.45, muted: false }] }) : Audio

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Mixer"); note: root.audio.streams.length || "" }
    Flickable {
        id: flick
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        contentHeight: rows.height
        Column {
            id: rows
            width: flick.width; spacing: 8
            LevelRow { visible: root.audio.available; text: I18n.tr("System"); icon: root.audio.icon; value: root.audio.volume; dim: root.audio.muted; onMoved: v => root.audio.setVolume(v); onIconClicked: root.audio.toggleMute() }
            Repeater {
                model: root.audio.streams.length            // by number: a new list must not take the slider from under the hand
                LevelRow {
                    required property int index
                    readonly property var stream: root.audio.streams[index] || ({ id: 0, name: "", icon: "", volume: 0, muted: false })
                    text: stream.name; app: stream.icon || ""; icon: "audio-x-generic-symbolic"; value: stream.volume; dim: stream.muted
                    onMoved: v => root.audio.setStreamVolume(stream.id, v)
                    onIconClicked: root.audio.toggleStreamMute(stream.id)
                }
            }
            Text {
                visible: root.audio.streams.length === 0
                width: parent.width; topPadding: 8; horizontalAlignment: Text.AlignHCenter
                text: I18n.tr("Nothing is playing"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
            }
        }
    }
}
