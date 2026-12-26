import QtQuick
import Kvarts 1.0

// Linear progress bar in the Kvarts style. Supports determinate (0..1), indeterminate, and paused states. With animations
// off the indeterminate one stands still in the middle. `name`: what is going on, for those who hear the screen.
Rectangle {
    id: root
    property real value: 0
    property bool indeterminate: false
    property bool paused: false
    property int barHeight: 4
    property string name: ""

    readonly property real clamped: Math.max(0, Math.min(1, value))
    readonly property color fillColor: paused ? Theme.gold : Theme.accent

    implicitWidth: 120
    implicitHeight: barHeight
    height: barHeight
    radius: 0
    color: Theme.line
    clip: true
    Accessible.role: Accessible.ProgressBar
    Accessible.name: name
    Accessible.description: indeterminate ? "" : Math.round(clamped * 100) + " %"

    Rectangle {
        visible: !root.indeterminate
        anchors { top: parent.top; bottom: parent.bottom; left: parent.left }
        width: Math.round(parent.width * root.clamped)
        radius: parent.radius
        color: root.fillColor

        Behavior on width {
            NumberAnimation { duration: Anim.fast; easing.type: Easing.OutCubic }
        }
    }

    Rectangle {
        id: pulse
        visible: root.indeterminate
        anchors { top: parent.top; bottom: parent.bottom }
        width: Math.max(32, Math.round(parent.width * 0.28))
        radius: parent.radius
        color: root.fillColor
        x: Math.round((root.width - width) / 2)

        SequentialAnimation on x {
            running: root.visible && root.indeterminate && Anim.on
            onRunningChanged: if (!running) pulse.x = Qt.binding(() => Math.round((root.width - pulse.width) / 2))
            loops: Animation.Infinite
            NumberAnimation { from: -pulse.width; to: root.width; duration: 950; easing.type: Easing.InOutQuad }
        }
    }
}
