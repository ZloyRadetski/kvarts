import QtQuick
import Kvarts 1.0

// A small button with a word on it. `on`: it is switched on, or the main action (white, black letters).
// `chosen`: it is the current one of several (a bright frame, not white). `labelFont`: a family of its own (the name of a font). `asWritten` does nothing now: every label keeps its letters.
// `tip`: what it does, in words, with its keys (`shortcut`) under the pointer; a button without a label always has one.
// `quiet`: no plate and no frame until the pointer is on it (a bar of glyphs). A label wider than the button is cut with "…".
Surface {
    id: root
    property string text: ""
    property bool on: false
    property bool chosen: false
    property bool asWritten: false
    property bool quiet: false
    property string tip: ""
    property string shortcut: ""
    property string labelFont: Theme.fontUi
    readonly property bool lit: ma.containsMouse || chosen
    signal clicked()
    implicitWidth: label.implicitWidth + 20; implicitHeight: Theme.ctlH
    radius: Theme.rCtl
    color: on ? Theme.accent : ma.pressed ? Theme.plate : ma.containsMouse || chosen ? Theme.raised : quiet ? "transparent" : Theme.button
    border.color: on ? Theme.accent : quiet ? "transparent" : chosen ? Theme.inkBright : Theme.line
    border.width: chosen && !on && !quiet ? 2 : Theme.border
    Behavior on color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
    opacity: enabled ? 1 : 0.4
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: text || tip
    Accessible.description: text !== "" ? tip : ""
    Accessible.checkable: on || chosen
    Accessible.checked: on || chosen
    Accessible.onPressAction: root.clicked()
    Keys.onSpacePressed: root.clicked()
    Keys.onReturnPressed: root.clicked()
    Keys.onEnterPressed: root.clicked()
    Text {
        id: label; anchors.centerIn: parent; text: root.text
        width: Math.min(implicitWidth, root.width - 20)
        color: root.on ? Theme.paper : Theme.inkBright
        Behavior on color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
        font.family: root.labelFont; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold; elide: Text.ElideRight
    }
    Corners { shown: root.activeFocus }
    Press { down: ma.pressed }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onPressed: if (hint.item) hint.item.dismiss(); onClicked: root.clicked() }
    Loader { id: hint; active: root.tip !== ""; sourceComponent: Tip { item: root; text: root.tip; shortcut: root.shortcut; hovered: ma.containsMouse || root.activeFocus } }
}
