import QtQuick

// Holds sleep back while `active`: what = "sleep" (no suspend) or "screen" (also no screen off).
// It has a connection of its own, so kvarts-sessiond lets go when this element or its process is gone.
// Needs the permission `idle.inhibit`. The screen lock is KWin's and is not held back.
Item {
    id: root
    property bool active: false
    property string what: "sleep"
    property string reason: ""

    function tell() { sock.send(active ? { cmd: "keep_awake", what, reason } : { cmd: "allow_sleep" }) }
    onActiveChanged: tell()
    onWhatChanged: tell()

    KvartsSocket {
        id: sock
        name: "session"
        onConnectedChanged: if (connected) root.tell()
    }
}
