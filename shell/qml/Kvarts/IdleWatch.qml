import Quickshell.Wayland
import QtQuick

// Has the user gone away? `idle` turns true after `timeout` seconds without input (told by KWin, no polling).
// With `respectInhibit` it stays false while something keeps the screen on (a video, a KeepAwake).
Item {
    id: root
    property real timeout: 60
    property bool respectInhibit: true
    readonly property bool idle: monitor.isIdle && !(respectInhibit && Session.awake === "screen")

    IdleMonitor {
        id: monitor
        enabled: root.enabled
        timeout: root.timeout
        respectInhibitors: root.respectInhibit
    }
}
