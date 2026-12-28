import QtQuick
import Kvarts 1.0

// A small capital label with a hairline to the edge; `note` is a value at the far end of the line, in digits' font;
// `action` is a small word at the very end that can be clicked (`acted()`), e.g. "Clear" or "Search"; Tab reaches it.
Item {
    id: root
    property string text: ""
    property string note: ""
    property color noteColor: Theme.ink
    property string action: ""
    property bool actionOn: false        // the action is running now (searching): it is drawn bright and blinks softly
    property bool big: false             // the head of a section, see SectionHead
    signal acted()
    width: parent ? parent.width : 0
    implicitHeight: big ? 36 : action !== "" ? 30 : 24
    Text {
        id: t; anchors.verticalCenter: parent.verticalCenter; text: root.text; color: root.big ? Theme.inkBright : Theme.dim
        width: Math.min(implicitWidth, root.width - (root.note ? n.width + 10 : 0) - (root.action ? a.width + 10 : 0)); elide: Text.ElideRight
        font.family: root.big ? Theme.fontUi : Theme.fontMono; font.pixelSize: root.big ? Theme.fTitle : Theme.fLabel; font.weight: root.big ? Font.Bold : Font.Medium
        font.letterSpacing: root.big ? 0 : Theme.track; font.capitalization: root.big ? Font.MixedCase : Theme.caps
    }
    Rectangle {
        visible: Style.label.rule
        anchors { left: t.right; leftMargin: 10; right: n.left; rightMargin: root.note ? 10 : 0; verticalCenter: parent.verticalCenter }
        height: 1; color: Theme.line
    }
    Text {
        id: n; anchors { right: a.left; rightMargin: root.action ? 10 : 0; verticalCenter: parent.verticalCenter }
        text: root.note; textFormat: Text.PlainText; color: root.noteColor
        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
    }
    Cut {
        id: a
        visible: root.action !== ""
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        width: visible ? at.implicitWidth + 16 : 0; height: 24; size: Theme.rCtl
        fill: am.pressed ? Style.quiet.press.fill : am.hovered ? Style.quiet.hover.fill : Style.quiet.fill
        Behavior on fill { ColorAnimation { duration: Anim.fast } }
        Text {
            id: at; anchors.centerIn: parent; text: root.action
            color: root.actionOn || am.hovered ? Theme.inkBright : Theme.ink
            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.Medium; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
            SequentialAnimation on opacity {
                running: root.actionOn && Anim.on; loops: Animation.Infinite
                onRunningChanged: if (!running) at.opacity = 1
                NumberAnimation { to: 0.45; duration: 600; easing.type: Easing.InOutSine }
                NumberAnimation { to: 1; duration: 600; easing.type: Easing.InOutSine }
            }
        }
        Press { down: am.pressed }
        HitArea { id: am; anchors.fill: parent; name: root.action; description: root.text; onClicked: root.acted() }
    }
}
