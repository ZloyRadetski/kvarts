import QtQuick
import Kvarts 1.0

// Says that something here shows the position of the track: Media asks the player for it only while anybody does.
//     MediaWatch { on: root.visible }
QtObject {
    id: root
    property bool on: false
    property bool counted: false      // `onOnChanged` may or may not come for the first value: never counted twice
    function count(now) { if (now !== counted) { counted = now; Media.watchers += now ? 1 : -1 } }
    onOnChanged: count(on)
    Component.onCompleted: count(on)
    Component.onDestruction: count(false)
}
