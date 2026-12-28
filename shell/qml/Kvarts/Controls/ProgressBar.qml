import QtQuick
import Kvarts 1.0

// A progress bar, drawn as `[part.progress]` of the style says. Supports determinate (0..1), indeterminate, and paused states. With animations
// off the indeterminate one stands still in the middle. `name`: what is going on, for those who hear the screen.
Item {
    id: root
    property real value: 0
    property bool indeterminate: false
    property bool paused: false
    property real barHeight: Style.progress.track
    property string name: ""

    readonly property real clamped: Math.max(0, Math.min(1, value))
    readonly property color fillColor: paused ? Theme.gold : Style.progress.fill

    implicitWidth: 120
    implicitHeight: barHeight
    height: barHeight
    clip: true
    Accessible.role: Accessible.ProgressBar
    Accessible.name: name
    Accessible.description: indeterminate ? "" : Math.round(clamped * 100) + " %"

    // where the moving piece of the indeterminate one begins
    property real pulse: Math.round((width - pulseWidth) / 2)
    readonly property real pulseWidth: Math.max(32, Math.round(width * 0.28))
    property real reach: Math.round(width * clamped)
    Behavior on reach { NumberAnimation { duration: Anim.fast; easing.type: Easing.OutCubic } }

    PartCode {
        id: own
        code: Style.progress.code
        api: Component { QtObject {
            readonly property real value: root.width > 0 ? root.reach / root.width : 0
            readonly property bool indeterminate: root.indeterminate
            readonly property real pulse: root.width > 0 ? root.pulse / root.width : 0        // where the moving piece begins
            readonly property real pulseWidth: root.width > 0 ? root.pulseWidth / root.width : 0
            readonly property bool paused: root.paused
            readonly property bool enabled: root.enabled
        } }
    }
    Track {
        visible: !own.drawn
        anchors.fill: parent
        tall: root.barHeight; round: Style.progress.round
        track: Style.progress.line; color: root.fillColor
        begin: root.indeterminate ? root.pulse : 0
        readonly property bool split: Style.progress.split > 0 && !root.indeterminate && root.reach > 0
        end: root.indeterminate ? root.pulse + root.pulseWidth : split ? Math.max(tall, root.reach) : root.reach
        next: split ? end + Style.progress.split : 0
    }
    SequentialAnimation on pulse {
        running: root.visible && root.indeterminate && Anim.on
        onRunningChanged: if (!running) root.pulse = Qt.binding(() => Math.round((root.width - root.pulseWidth) / 2))
        loops: Animation.Infinite
        NumberAnimation { from: -root.pulseWidth; to: root.width; duration: 950; easing.type: Easing.InOutQuad }
    }
}
