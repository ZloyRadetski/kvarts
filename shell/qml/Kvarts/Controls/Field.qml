import QtQuick
import Kvarts 1.0

// A line of text in a well; its hairline is bright while it is typed in. `name`: what is asked for, for those who hear the
// screen (the placeholder when it is not given). `icon`: a glyph before the text; `clearable`: a cross that empties the line.
//     Field { icon: "find"; clearable: true; placeholder: I18n.tr("Search"); onEdited: look(text) }
Item {
    id: root
    property alias text: input.text
    property alias echoMode: input.echoMode
    property string placeholder: ""
    property string name: ""
    property string icon: ""
    property bool clearable: false
    readonly property real lead: icon === "" ? 8 : 28
    readonly property bool canClear: clearable && enabled && input.text !== ""
    signal accepted()
    signal edited()         // typed by the user (not set from outside)
    readonly property alias inputFocus: input.activeFocus
    function focusNow() { input.forceActiveFocus() }
    function selectAll() { input.selectAll() }
    implicitHeight: Theme.ctlH
    readonly property var look: input.activeFocus ? Style.field.focus : hov.hovered ? Style.field.hover : Style.field
    Skin { id: art; look: root.look }
    Cut { anchors.fill: parent; size: Theme.radius * Style.field.radius; fill: art.drawn ? "transparent" : root.look.fill
          line: art.drawn && !input.activeFocus ? "transparent" : root.look.line
          Behavior on line { ColorAnimation { duration: Anim.fast } } }
    HoverHandler { id: hov; cursorShape: Qt.IBeamCursor }
    Corners { shown: input.activeFocus && (input.focusReason === Qt.TabFocusReason || input.focusReason === Qt.BacktabFocusReason) }
    opacity: enabled ? 1 : 0.4
    TextInput {
        id: input
        anchors { left: parent.left; right: parent.right; leftMargin: root.lead; rightMargin: root.canClear ? 30 : 8; verticalCenter: parent.verticalCenter }
        clip: true; color: root.look.text; selectionColor: Theme.accent; selectedTextColor: Theme.paper
        font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        activeFocusOnTab: true
        Accessible.role: Accessible.EditableText
        Accessible.name: root.name || root.placeholder
        onAccepted: root.accepted()
        onTextEdited: root.edited()
    }
    Text { visible: input.text === ""; anchors.verticalCenter: parent.verticalCenter; x: root.lead; width: parent.width - x - 8; elide: Text.ElideRight
           text: root.placeholder; color: Style.field.hint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    Icon { visible: root.icon !== ""; x: 8; anchors.verticalCenter: parent.verticalCenter; name: root.icon; size: 14; color: input.activeFocus ? Style.field.text : Theme.dim }
    GlyphButton {
        visible: root.canClear
        anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
        width: 24; height: 24; quiet: true; activeFocusOnTab: false
        icon: "window-close"; tip: I18n.trc("field", "Clear")
        onClicked: { input.text = ""; input.forceActiveFocus(); root.edited() }
    }
}
