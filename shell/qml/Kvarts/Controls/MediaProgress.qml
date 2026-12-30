import QtQuick
import Kvarts 1.0

// Where the current track is: a slider to seek with, the time gone and the length under it.
// Between the player's reports (once a second) the position runs on by itself, so the bar moves smoothly.
// `scaled`: the slider is drawn as a MarkedScale, as in the menu of the player.
Column {
    id: root
    property bool scaled: false
    readonly property MediaWatch watch: MediaWatch { on: root.visible }
    Component.onCompleted: pos = Media.position
    width: parent ? parent.width : 0
    spacing: 4

    property real pos: 0
    Connections {
        target: Media
        function onPositionChanged() {
            run.stop(); root.pos = Media.position
            if (Media.playing && Anim.on && root.visible) { run.to = Math.min(Media.length, Media.position + 1.2); run.restart() }
        }
        function onPlayingChanged() { if (!Media.playing) { run.stop(); root.pos = Media.position } }
    }
    NumberAnimation { id: run; target: root; property: "pos"; duration: 1200 }

    function clock(s) {
        s = Math.max(0, Math.floor(s))
        const h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), sec = String(s % 60).padStart(2, "0")
        return h > 0 ? h + ":" + String(m).padStart(2, "0") + ":" + sec : m + ":" + sec
    }
    Component { id: marks; MarkedScale { value: slider.shown } }
    LevelSlider {
        id: slider
        width: parent.width; implicitHeight: root.scaled ? 38 : 20
        face: root.scaled ? marks : null
        enabled: Media.canSeek
        name: I18n.trc("playback", "Position")
        value: wanted >= 0 ? wanted : Media.length > 0 ? Math.min(1, root.pos / Media.length) : 0
        step: 5 / Math.max(1, Media.length)
        // while dragging only the times follow; the player is asked once, on release
        property real wanted: -1
        onMoved: v => { if (dragging) wanted = v; else Media.seek(v * Media.length) }
        onReleased: { if (wanted >= 0) Media.seek(wanted * Media.length); wanted = -1 }
        onCanceled: wanted = -1
    }
    Item {
        width: parent.width; height: 14
        Text { text: root.clock(slider.wanted >= 0 ? slider.wanted * Media.length : root.pos); color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
        Text { anchors.right: parent.right; text: "−" + root.clock(Media.length - (slider.wanted >= 0 ? slider.wanted * Media.length : root.pos))
               color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
    }
}
