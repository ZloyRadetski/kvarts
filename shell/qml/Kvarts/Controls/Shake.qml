import QtQuick
import Kvarts 1.0

// A "no" shake of an item: call `start()`. Bind `x` of a Translate (or the item's own offset) to `offset`,
// so that anchors and layouts stay as they were.
SequentialAnimation {
    id: root
    property real offset: 0
    property int step: Anim.ms(55)
    NumberAnimation { target: root; property: "offset"; to: -14; duration: root.step; easing.type: Easing.OutQuad }
    NumberAnimation { target: root; property: "offset"; to: 12; duration: root.step; easing.type: Easing.InOutQuad }
    NumberAnimation { target: root; property: "offset"; to: -8; duration: root.step; easing.type: Easing.InOutQuad }
    NumberAnimation { target: root; property: "offset"; to: 5; duration: root.step; easing.type: Easing.InOutQuad }
    NumberAnimation { target: root; property: "offset"; to: 0; duration: root.step; easing.type: Easing.OutQuad }
}
