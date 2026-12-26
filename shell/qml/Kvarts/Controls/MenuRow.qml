import QtQuick
import Kvarts 1.0

// A row of a menu. The chosen one is raised, its name is bright and a check mark stands at its end; hovering raises a row too.
//     MenuRow { text: "Speakers"; current: true }
//     MenuRow { text: "Close"; danger: true }         MenuRow { text: "Lock"; Icon { name: "…" } }
// `checkable`: a box before the name, ticked while `checked` (a switch of a menu; do not give it a `lead` then). `radio`:
// one of several, say the chosen one with `current`. `branch`: 0 a plain row, 1 opens rows of its own (they are folded),
// 2 they are shown: the arrows of a menu use it.
Surface {
    id: root
    property string text: ""
    property string sub: ""
    property string trail: ""           // at the right end
    property bool current: false
    property bool danger: false
    property int indent: 0
    property bool checkable: false
    property bool checked: false
    property bool radio: false
    property int branch: 0
    readonly property bool isMenuRow: true
    property bool hovered: ma.containsMouse
    property color fg: danger ? Theme.redBright : enabled ? Theme.inkBright : Theme.faint
    default property alias lead: leadBox.data
    signal clicked()
    signal pointed()
    width: parent ? parent.width : 0
    implicitHeight: sub !== "" ? Theme.rowH : Theme.itemH
    radius: Theme.rCtl; border.width: 0
    color: enabled && ma.pressed ? Theme.plate : current || enabled && ma.containsMouse ? Theme.raised : "transparent"
    activeFocusOnTab: true
    Accessible.role: radio ? Accessible.RadioButton : checkable ? Accessible.CheckBox : Accessible.MenuItem
    Accessible.name: text
    Accessible.description: sub !== "" ? sub : branch > 0 ? "" : trail
    Accessible.checkable: checkable || radio || current
    Accessible.checked: checkable ? checked : current
    Accessible.focusable: true
    Accessible.onPressAction: root.clicked()
    Accessible.onToggleAction: root.clicked()
    Keys.onReturnPressed: root.clicked()
    Keys.onEnterPressed: root.clicked()
    Keys.onSpacePressed: root.clicked()
    Behavior on fg { ColorAnimation { duration: Anim.ms(120) } }
    Behavior on color { ColorAnimation { duration: Anim.ms(120) } }
    Item { id: leadBox; x: 8 + root.indent; width: 20; height: 20; anchors.verticalCenter: parent.verticalCenter; opacity: root.enabled ? 1 : 0.4 }
    Cut {
        visible: root.checkable
        x: 11 + root.indent; anchors.verticalCenter: parent.verticalCenter
        width: 14; height: 14; size: Math.min(3, Theme.radius); fill: "transparent"
        line: root.checked ? Theme.inkBright : Theme.faint; opacity: root.enabled ? 1 : 0.4
        Icon { visible: root.checked; anchors.centerIn: parent; size: 14; name: "object-select"; color: Theme.inkBright }
    }
    Column {
        anchors.verticalCenter: parent.verticalCenter
        x: (leadBox.children.length || root.checkable ? 36 : 10) + root.indent
        width: parent.width - x - (trailText.visible ? trailText.width + 18 : 10) - (root.current ? 20 : 0)
        spacing: 1
        Text { width: parent.width; elide: Text.ElideRight; text: root.text; color: root.fg
               font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: root.current ? Font.DemiBold : Font.Normal }
        Text { width: parent.width; elide: Text.ElideRight; visible: text !== ""; text: root.sub
               color: root.enabled ? Theme.dim : Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
    }
    Text { id: trailText; visible: text !== ""; text: root.trail; color: root.enabled ? Theme.dim : Theme.faint
           anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
           font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
    Icon { visible: root.current; name: "object-select"; size: 14; color: Theme.inkBright
           anchors { right: parent.right; rightMargin: trailText.visible ? trailText.width + 20 : 10; verticalCenter: parent.verticalCenter } }
    Corners { shown: root.activeFocus; gap: 1 }
    Press { down: ma.pressed; amount: 0.98 }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true
                onClicked: root.clicked()
                onPositionChanged: root.pointed() }
}
