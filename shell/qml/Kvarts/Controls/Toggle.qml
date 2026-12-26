import QtQuick
import Kvarts 1.0

// A switch: a square knob in a cut plate, white when it is on. `toggled(on)` asks; the owner sets `checked`, so what is drawn is what the system says.
// `name` and `description` are what a screen reader hears; SwitchRow gives them. `framed`: off, it gets a frame that can be
// seen against what is under it (SwitchRow asks for it).
Item {
    id: root
    property bool checked: false
    property string name: ""
    property string description: ""
    property bool framed: false
    signal toggled(bool on)
    implicitWidth: 34; implicitHeight: 18
    activeFocusOnTab: true
    Keys.onSpacePressed: root.toggled(!checked)
    Keys.onReturnPressed: root.toggled(!checked)
    Keys.onEnterPressed: root.toggled(!checked)
    Accessible.role: Accessible.CheckBox
    Accessible.name: name
    Accessible.description: description
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.focusable: true
    Accessible.onToggleAction: root.toggled(!checked)
    Accessible.onPressAction: root.toggled(!checked)
    opacity: enabled ? 1 : 0.4
    Corners { shown: root.activeFocus }
    Cut {
        anchors.fill: parent; size: Theme.rToggle
        fill: root.checked ? Theme.accent : Theme.plate
        // the plate alone is too faint against what lies under it
        line: root.framed && !root.checked ? Theme.faint : "transparent"
        Behavior on fill { ColorAnimation { duration: Anim.ms(140) } }
        // the square knob
        Rectangle {
            width: 12; height: 12; y: 3; x: root.checked ? parent.width - width - 3 : 3
            color: root.checked ? Theme.paper : Theme.dim
            Behavior on color { ColorAnimation { duration: Anim.ms(140) } }
            Behavior on x { NumberAnimation { duration: Anim.ms(120) } }
        }
    }
    Press { down: ma.pressed; amount: 0.92 }
    MouseArea { id: ma; anchors.fill: parent; anchors.margins: -4; onClicked: root.toggled(!root.checked) }
}
