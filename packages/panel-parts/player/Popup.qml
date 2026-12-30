import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the media player applet. Its picture is the cover, drawn in grain and moved by the music (or the cover as it
// is, by the setting); then the track, where it is, the buttons, and the players to choose from when there are several
MenuColumn {
    id: root
    spacing: Theme.s3
    property string look: "grain"       // or "picture"
    readonly property bool plain: look === "picture"

    property Component hero: Component {
        Item {
            id: top
            implicitHeight: root.plain ? 300 : Math.round(width * 0.78)
            function play() { if (cover.ready) cover.play(); else record.play() }
            // the sound is reported as silence only once: the last bands stay while the light goes out
            property var bands: []
            readonly property bool listens: visible && !root.plain && Media.playing && Anim.on && !Anim.less
            property bool watching: false
            onListensChanged: listen()
            Component.onCompleted: listen()
            Component.onDestruction: if (watching) Spectrum.unwatch()
            function listen() { if (listens === watching) return; watching = listens; if (listens) Spectrum.watch(); else Spectrum.unwatch() }
            Connections { target: Spectrum; enabled: top.watching; function onBandsChanged() { if (Spectrum.active) top.bands = Spectrum.resample(32) } }

            // no cover: a record
            Grain {
                id: record
                visible: !root.plain && !cover.ready; anchors.fill: parent; grain: 7; color: Theme.dim
                cell: (x, y, w, h) => {
                    const d = Math.hypot(x - w / 2, y - h / 2 - 12) / (h * 0.4)
                    return d > 1 ? [0.8, 0, 1] : d < 0.07 ? null : d < 0.32 ? [3.4, 0, d] : [1.2 + 1.3 * Math.abs(Math.sin(d * 19)), 0, d]
                }
            }
            GrainCover {
                id: cover
                visible: !root.plain
                anchors { fill: parent; margins: Theme.border }
                grain: 7; source: root.plain ? "" : Media.art; bands: top.bands; beat: top.watching && Spectrum.active ? 1 : 0
            }
            // the name of the menu is read over the picture
            Rectangle { visible: !root.plain; x: Theme.border; y: Theme.border; width: parent.width - 2 * x; height: Theme.headH + Theme.s3
                        gradient: Gradient { GradientStop { position: 0.3; color: Theme.well } GradientStop { position: 1; color: Qt.alpha(Theme.well, 0) } } }
            CoverArt {
                visible: root.plain
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: Theme.s3 }
                width: parent.height - Theme.headH - Theme.s3; height: width; radius: Theme.radius
                source: root.plain ? Media.art : ""; playing: Media.playing
                // a breath: it is a little smaller while paused
                scale: Media.playing ? 1 : 0.94
                Behavior on scale { NumberAnimation { duration: Anim.ms(420); easing.type: Easing.OutBack } }
            }
        }
    }

    // the track: it slides in anew when it changes
    Item {
        width: parent.width; height: track.implicitHeight
        Column {
            id: track
            width: parent.width; spacing: Theme.s1
            property string key: Media.title + "\u0001" + Media.artist
            onKeyChanged: swap.restart()
            ParallelAnimation {
                id: swap
                NumberAnimation { target: track; property: "opacity"; from: 0; to: 1; duration: Anim.change; easing.type: Easing.OutCubic }
                NumberAnimation { target: shift; property: "x"; from: 14; to: 0; duration: Anim.ms(300); easing.type: Easing.OutCubic }
            }
            transform: Translate { id: shift }
            Text { width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                   text: Media.title || I18n.tr("Nothing is playing"); textFormat: Text.PlainText; color: Theme.inkBright
                   font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.ExtraBold }
            Text { visible: text !== ""; width: parent.width; elide: Text.ElideRight
                   text: [Media.artist, Media.album].filter(t => !!t).join(" · "); textFormat: Text.PlainText; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fRow }
        }
    }
    MediaProgress { visible: Media.length > 0; scaled: true }
    MediaButtons { width: parent.width; size: 56; extras: true; spread: true }

    Row {
        id: few
        visible: Media.players.length > 1 && Media.players.length < 4
        width: parent.width; spacing: Theme.s2
        Repeater {
            model: few.visible ? Media.players : []
            TextButton { required property var modelData; width: (few.width - (Media.players.length - 1) * Theme.s2) / Media.players.length; height: 40; asWritten: true
                         text: modelData.name; chosen: modelData.name === Media.current; onClicked: Media.select(modelData.name) }
        }
    }
    Column {
        visible: Media.players.length > 3
        width: parent.width; spacing: 2
        Repeater {
            model: Media.players.length > 3 ? Media.players : []
            MenuRow {
                id: plRow
                required property var modelData
                text: modelData.name; sub: [modelData.artist, modelData.title].filter(t => !!t).join(" · ")
                current: modelData.name === Media.current; onClicked: Media.select(modelData.name)
                Icon { anchors.centerIn: parent; size: 16; color: plRow.fg
                       name: modelData.playing ? "media-playback-start-symbolic" : "media-playback-pause-symbolic" }
            }
        }
    }
}
