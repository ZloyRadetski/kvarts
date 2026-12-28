import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The name of an entry while it is typed anew: Enter keeps it, Esc or a click elsewhere does not.
Surface {
    id: root
    required property var picker
    required property var entry
    height: 24
    radius: Theme.rTag
    color: Style.field.fill
    border.width: Theme.border; border.color: Style.field.focus.line

    TextInput {
        id: input
        anchors { fill: parent; leftMargin: 6; rightMargin: 6 }
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        Accessible.role: Accessible.EditableText
        Accessible.name: I18n.tr("New name")
        color: Theme.inkBright
        selectionColor: Theme.plate
        selectedTextColor: Theme.inkBright
        font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        Component.onCompleted: {
            text = root.entry.name
            forceActiveFocus()
            const dot = root.entry.is_dir ? -1 : text.lastIndexOf(".")
            select(0, dot > 0 ? dot : text.length)
        }
        onAccepted: root.picker.commitInlineRename(text)
        Keys.onEscapePressed: root.picker.cancelInlineRename()
        onActiveFocusChanged: if (!activeFocus && root.picker.renamingPath === root.entry.path) root.picker.cancelInlineRename()
    }
}
