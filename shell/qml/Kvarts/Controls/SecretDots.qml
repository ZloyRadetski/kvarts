import QtQuick
import Kvarts 1.0

// The dots of a password field, drawn over its TextInput so that each new one can grow past its size and settle.
// Put it inside the input, and give the input `color: "transparent"` and an empty `cursorDelegate` while it shows.
Item {
    id: root
    required property TextInput input
    property color colour: Theme.inkBright
    readonly property int step: 14
    readonly property int size: 8
    // long passwords slide left so that the caret stays in sight
    readonly property real shift: Math.min(0, width - input.cursorPosition * step - 2)
    anchors.fill: parent
    clip: true

    function sync() {
        const n = input.length
        // new dots appear where they were typed
        while (dots.count < n) dots.insert(Math.max(0, Math.min(dots.count, input.cursorPosition - 1)), {})
        if (dots.count > n) dots.remove(n, dots.count - n)
    }
    Connections { target: root.input; function onTextChanged() { root.sync() } }
    Component.onCompleted: sync()
    ListModel { id: dots }

    Row {
        x: root.shift
        anchors.verticalCenter: parent.verticalCenter
        Repeater {
            model: dots
            Item {
                width: root.step; height: root.size
                Rectangle {
                    id: dot
                    anchors.centerIn: parent
                    width: root.size; height: root.size; radius: root.size / 2
                    color: root.colour; antialiasing: true
                    NumberAnimation on scale {
                        from: 0; to: 1; duration: Anim.ms(260)
                        easing.type: Easing.OutBack; easing.overshoot: 4
                    }
                }
            }
        }
    }
    Rectangle {
        x: root.shift + root.input.cursorPosition * root.step
        anchors.verticalCenter: parent.verticalCenter
        width: 1; height: Theme.fRow + 4; color: root.colour
        visible: root.input.activeFocus && !root.input.readOnly && root.input.length > 0
    }
}
