import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the media player applet: the cover large, the track, where it is,
// the buttons; then the players to choose from when there are several
MenuColumn {
    id: root
    spacing: 10

    Item {
        id: hero
        width: parent.width
        height: col.implicitHeight + 24
        Column {
            id: col
            y: 14; width: parent.width - 24; x: 12
            spacing: 12
            CoverArt {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(220, parent.width - 60); height: width
                radius: Theme.radius
                source: Media.art; playing: Media.playing
                // a breath: it is a little smaller while paused
                scale: Media.playing ? 1 : 0.94
                Behavior on scale { NumberAnimation { duration: Anim.ms(420); easing.type: Easing.OutBack } }
            }
            // the track: it slides in anew when it changes
            Column {
                id: track
                width: parent.width; spacing: 3
                property string key: Media.title + "\u0001" + Media.artist
                onKeyChanged: { swap.restart() }
                SequentialAnimation {
                    id: swap
                    ParallelAnimation {
                        NumberAnimation { target: track; property: "opacity"; from: 0; to: 1; duration: Anim.change; easing.type: Easing.OutCubic }
                        NumberAnimation { target: shift; property: "x"; from: 14; to: 0; duration: Anim.ms(300); easing.type: Easing.OutCubic }
                    }
                }
                transform: Translate { id: shift }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                       text: Media.title || I18n.tr("Nothing is playing"); textFormat: Text.PlainText; color: Theme.inkBright
                       font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                Text { visible: text !== ""; width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                       text: Media.artist; textFormat: Text.PlainText; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                Text { visible: text !== ""; width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                       text: Media.album; textFormat: Text.PlainText; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
            }
            MediaProgress { visible: Media.length > 0 }
            MediaButtons { anchors.horizontalCenter: parent.horizontalCenter; size: 48; extras: true }
        }
    }

    SectionLabel { text: I18n.tr("Players"); visible: players.visible; note: String(Media.players.length).padStart(2, "0") }
    Column {
        id: players
        visible: Media.players.length > 1
        width: parent.width; spacing: 2
        Repeater {
            model: Media.players
            MenuRow {
                id: plRow
                required property var modelData
                width: players.width; text: modelData.name; sub: [modelData.artist, modelData.title].filter(t => !!t).join(" — ")
                current: modelData.name === Media.current; onClicked: Media.select(modelData.name)
                Icon { anchors.centerIn: parent; size: 16; color: plRow.fg
                       name: modelData.playing ? "media-playback-start-symbolic" : "media-playback-pause-symbolic" }
            }
        }
    }
}
