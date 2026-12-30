import QtQuick
import Kvarts 1.0

// Says that something here shows the position of the track: Media asks the player for it only while anybody does.
// What is shown is read from `media`: Media, or with `sample` a made-up track, for a picture of the thing (a preset's
// preview), which asks no player.
//     MediaWatch { id: watch; on: root.visible }
//     Text { text: watch.media.title }
QtObject {
    id: root
    property bool on: false
    property bool sample: false
    readonly property var media: sample ? made : Media
    readonly property QtObject made: QtObject {
        readonly property bool active: true
        readonly property bool playing: true
        readonly property string title: I18n.tr("Song title")
        readonly property string artist: I18n.tr("Artist")
        readonly property string art: ""
        readonly property real length: 220
        readonly property real progress: 0.4
        readonly property bool canSeek: false
        readonly property bool canNext: true
        readonly property bool canPrevious: true
        readonly property string shuffle: ""
        readonly property string loop: ""
        function playPause() {}
        function next() {}
        function previous() {}
        function seek(s) {}
        function setShuffle(on) {}
        function cycleLoop() {}
    }
    property bool counted: false      // `onOnChanged` may or may not come for the first value: never counted twice
    function count() {
        const now = on && !sample
        if (now !== counted) { counted = now; Media.watchers += now ? 1 : -1 }
    }
    onOnChanged: count()
    onSampleChanged: count()
    Component.onCompleted: count()
    Component.onDestruction: if (counted) Media.watchers -= 1
}
