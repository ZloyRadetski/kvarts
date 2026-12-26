import QtQuick

// The time for a clock label. Without `seconds` it wakes once a minute, on the minute (a second-by-second
// timer was 86 400 redraws a day in every panel of every screen); with `seconds` once a second.
QtObject {
    id: root
    property date now: new Date()
    property bool seconds: false
    readonly property int _wait: seconds ? 1000 : 60000 - Date.now() % 60000 + 20
    onSecondsChanged: { now = new Date(); tick.interval = _wait }
    property Timer _tick: Timer {
        id: tick
        running: true; repeat: true; interval: root._wait
        onTriggered: { root.now = new Date(); interval = root._wait }
    }
}
