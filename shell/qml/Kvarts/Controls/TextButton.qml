import QtQuick
import Kvarts 1.0

// A small button with a word on it. `on`: it is switched on, or the main action (white, black letters).
// `chosen`: it is the current one of several (a bright frame, not white). `labelFont`: a family of its own (the name of a font). `asWritten` does nothing now: every label keeps its letters.
// `tip`: what it does, in words, with its keys (`shortcut`) under the pointer; a button without a label always has one.
// `sign`: a glyph before the word.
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
    property string sign: ""
    property string labelFont: Theme.fontUi
    readonly property bool lit: ma.containsMouse || chosen
    signal clicked()
    readonly property real lead: sign !== "" ? 16 + Theme.s2 : 0
    implicitWidth: label.implicitWidth + lead + 20; implicitHeight: Theme.ctlH
    // the look of the state it is in
    readonly property var look: { const b = on || !quiet ? Style.button : Style.quiet; return on ? b.on : ma.pressed ? b.press : lit ? b.hover : b }
    readonly property bool marked: chosen && !on && !quiet
    radius: Theme.radius * Style.button.radius
    color: look.fill
    border.color: marked ? Style.button.mark : look.line
    border.width: marked ? Style.button.mark_width : Theme.border
    Behavior on color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
    opacity: enabled ? Style.button.opacity : Style.button.off.opacity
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
    skin: look
    ring: marked
    covered: own.drawn
    PartCode {
        id: own
        code: root.quiet ? "" : Style.button.code
        api: Component { QtObject {
            readonly property bool pressed: ma.pressed
            readonly property bool hovered: ma.containsMouse
            readonly property bool on: root.on
            readonly property bool chosen: root.chosen
            readonly property bool focused: root.activeFocus
            readonly property bool enabled: root.enabled
        } }
    }
    Text {
        id: label; anchors.centerIn: parent; anchors.horizontalCenterOffset: root.lead / 2; text: root.text
        width: Math.min(implicitWidth, root.width - root.lead - 20)
        color: root.quiet && !root.on ? Style.quiet.hover.text : root.look.text     // a word stays readable, only a glyph is dim at rest
        Behavior on color { ColorAnimation { duration: Anim.ms(160); easing.type: Easing.OutCubic } }
        font.family: root.labelFont; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold; elide: Text.ElideRight
    }
    Icon { visible: root.sign !== ""; anchors { right: label.left; rightMargin: Theme.s2; verticalCenter: parent.verticalCenter } name: root.sign; size: 16; color: label.color }
    Glide { on: ma.containsMouse && root.enabled; radius: root.radius }
    Corners { shown: root.activeFocus }
    Press { down: ma.pressed }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onPressed: if (hint.item) hint.item.dismiss(); onClicked: root.clicked() }
    Loader { id: hint; active: root.tip !== ""; sourceComponent: Tip { item: root; text: root.tip; shortcut: root.shortcut; hovered: ma.containsMouse || root.activeFocus } }
}
