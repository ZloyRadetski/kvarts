import QtQuick
import Kvarts 1.0

// Tactile feel: the button shrinks a little while it is held and springs back on release.
// Put it inside any button; it follows the animation settings (off = no change at all).
//     Press { down: ma.pressed }                       // the parent shrinks
//     Press { target: plate; down: ma.pressed; amount: 0.9 }
Item {
    id: root
    property Item target: parent
    property bool down: false
    property real amount: 0.94            // the size while held
    visible: false; width: 0; height: 0

    property real k: down ? amount : 1
    Behavior on k { NumberAnimation { duration: root.down ? Anim.ms(70) : Anim.ms(150); easing.type: root.down ? Easing.OutQuad : Easing.OutBack } }
    Binding { target: root.target; property: "scale"; value: root.k; when: root.target !== null && (root.k !== 1 || root.down) }
}
