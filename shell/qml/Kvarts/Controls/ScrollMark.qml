import QtQuick
import Kvarts 1.0

// A thin bar at the right edge while there is more than fits: brighter while it moves. It lies beside the Flickable.
//     Flickable { id: flick }   ScrollMark { of: flick }
Rectangle {
    id: root
    required property Flickable of
    readonly property real k: of.height / Math.max(1, of.contentHeight)
    visible: k < 1
    anchors.right: parent.right; anchors.rightMargin: 3
    y: of.y + of.contentY * k; width: Style.scroll.track; height: Math.max(24, of.height * k)
    radius: Style.scroll.round ? width / 2 : 0
    color: Style.scroll.fill; opacity: of.moving ? 0.7 : 0.25
    Behavior on opacity { NumberAnimation { duration: Anim.appear } }
}
