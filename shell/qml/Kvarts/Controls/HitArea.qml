import QtQuick
import Kvarts 1.0

// The part of a thing that is clicked, in place of a bare MouseArea: it can be reached by Tab, Enter and Space press it, a
// screen reader hears its name, the focus shows as brackets, and it is never smaller than `least`. It draws nothing else:
// the plate and the press shrink stay with the owner (`hovered`, `pressed`).
//     HitArea { anchors.fill: parent; name: I18n.tr("Mute"); checkable: true; checked: muted; onClicked: toggleMute() }
//
//   name, description   what it is called and what else to say; without a name the `tip` is used
//   role                Accessible.Button unless said otherwise; checkable, checked: a state to say
//   tip, shortcut       a hint inside a window (Tip). On a panel use a BarTip of your own
//   tabFocus            false: Tab passes it by (where a window takes no keyboard)
//   acceptedButtons     add Qt.MiddleButton / Qt.RightButton to get middleClicked / rightClicked
//   wheels              true: the wheel is taken and given to wheel(event); otherwise it goes on to what is under
//   pointing            a pointing hand under the pointer
//   ring, gap           whether focus brackets are drawn, and how far outside
//   least               the smallest side of the area that answers the pointer (20); implicit size is the usual 28
// Signals: clicked(mouse), middleClicked(mouse), rightClicked(mouse), wheel(event). `mouse` is null when it came from the
// keyboard: Enter or Space is a click, the Menu key or Shift+F10 is a right click.
Item {
    id: root
    property string name: ""
    property string description: ""
    property int role: Accessible.Button
    property bool checkable: false
    property bool checked: false
    property string tip: ""
    property string shortcut: ""
    property bool tabFocus: true
    property alias acceptedButtons: ma.acceptedButtons
    property bool wheels: false
    property bool pointing: false
    property bool ring: true
    property real gap: 1
    property int least: 20
    readonly property alias hovered: ma.containsMouse
    readonly property alias pressed: ma.pressed
    readonly property alias pressedButtons: ma.pressedButtons
    signal clicked(var mouse)
    signal middleClicked(var mouse)
    signal rightClicked(var mouse)
    signal wheel(var event)

    implicitWidth: 28; implicitHeight: 28
    activeFocusOnTab: tabFocus
    Accessible.role: role
    Accessible.name: name || tip
    Accessible.description: description !== "" ? description : name !== "" ? tip : ""
    Accessible.checkable: checkable
    Accessible.checked: checked
    Accessible.focusable: true
    Accessible.onPressAction: root.clicked(null)
    Accessible.onToggleAction: root.clicked(null)
    Keys.onPressed: e => {
        const menu = e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier))
        const press = e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space
        if (!press && !(menu && (ma.acceptedButtons & Qt.RightButton))) return
        e.accepted = true
        if (e.isAutoRepeat) return
        if (press) root.clicked(null)
        else root.rightClicked(null)
    }
    Corners { shown: root.ring && root.activeFocus; gap: root.gap }
    Loader { id: hint; active: root.tip !== ""; sourceComponent: Tip { item: root; text: root.tip; shortcut: root.shortcut; hovered: ma.containsMouse || root.activeFocus } }
    MouseArea {
        id: ma
        anchors {
            fill: parent
            leftMargin: -Math.max(0, (root.least - root.width) / 2); rightMargin: anchors.leftMargin
            topMargin: -Math.max(0, (root.least - root.height) / 2); bottomMargin: anchors.topMargin
        }
        hoverEnabled: true
        cursorShape: root.pointing ? Qt.PointingHandCursor : undefined
        onPressed: if (hint.item) hint.item.dismiss()
        onClicked: m => {
            if (m.button === Qt.RightButton) root.rightClicked(m)
            else if (m.button === Qt.MiddleButton) root.middleClicked(m)
            else root.clicked(m)
        }
        onWheel: w => { if (root.wheels) root.wheel(w); else w.accepted = false }
    }
}
