import QtQuick
import Kvarts 1.0

// How long a notification stays: a line on the edge of its card that gets shorter. It stands still while the pointer
// is over the card. Nothing is drawn for one that stays until it is dismissed, or when the user switched it off.
//     NoteTime { anchors.fill: parent; noteId: slot.nid }
Item {
    id: root
    required property int noteId
    property real size: Theme.radius        // the corners of the card
    readonly property var clock: Notifications.clocks[noteId]
    property real share: 0                  // 0..1
    visible: share > 0 && Config.get("notifications.time_line", true)

    onClockChanged: follow()
    onVisibleChanged: if (visible) follow()
    Component.onCompleted: follow()
    function follow() {
        // when it goes, the line goes with it as it is
        run.stop(); fill.stop()
        if (!clock) return
        const rest = clock.held ? clock.left : Math.max(0, clock.left - (Date.now() - clock.at))
        if (clock.held) { fill.to = rest / clock.total; fill.start(); return }
        share = rest / clock.total
        run.duration = rest
        if (Anim.on) run.start()
    }
    NumberAnimation { id: run; target: root; property: "share"; to: 0 }
    NumberAnimation { id: fill; target: root; property: "share"; duration: Anim.appear; easing.type: Easing.OutCubic }
    // with animations off it is told in steps
    Timer {
        interval: 1000; repeat: true; running: !Anim.on && root.visible && root.clock !== undefined && !root.clock.held
        onTriggered: root.follow()
    }
    Cut {
        anchors.fill: parent
        size: root.size; fill: "transparent"
        line: Theme.ink; lineWidth: 2 * Theme.border
        lineFrom: 1 - root.share
    }
}
