import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The keys of the file manager (F1).
Modal {
    id: root
    title: I18n.tr("Keys")
    cardWidth: 760
    onDismissed: open = false
    readonly property var groups: [
        { name: I18n.tr("Go"), keys: [
            ["Enter", I18n.tr("Open")], ["Alt+← / Alt+→", I18n.tr("Back and forward")], ["Alt+↑", I18n.tr("To the folder above")], ["Ctrl+L", I18n.tr("Type the path")],
            ["Tab", I18n.tr("To the places and the buttons")], ["Ctrl+T", I18n.tr("New tab")], ["Ctrl+W", I18n.tr("Close the tab")], ["Ctrl+Shift+T", I18n.tr("Closed tab again")], ["Ctrl+Tab", I18n.tr("Next tab")], ["Ctrl+N", I18n.tr("New window")] ] },
        { name: I18n.tr("See"), keys: [
            ["Space", I18n.tr("Quick look")], ["Ctrl+1 / 2 / 3", I18n.tr("Tiles, list, columns")], ["Ctrl++ / Ctrl+−", I18n.tr("Bigger and smaller")], ["Ctrl+H", I18n.tr("Show hidden files")],
            ["Ctrl+F", I18n.tr("Search")], ["F3", I18n.tr("Two folders side by side")], ["F5", I18n.tr("Refresh")], ["F10", I18n.tr("View and other actions")] ] },
        { name: I18n.tr("Choose"), keys: [
            ["Ctrl+A", I18n.tr("Everything")], ["Ctrl+Shift+I", I18n.tr("The other files instead")], ["Shift+↑ / ↓", I18n.tr("More, one by one")], ["Esc", I18n.tr("Nothing")], ["Shift+F10", I18n.tr("The menu of the file")] ] },
        { name: I18n.tr("Change"), keys: [
            ["Ctrl+C / X / V", I18n.tr("Copy, cut, paste")], ["F2", I18n.tr("Rename")], ["Ctrl+D", I18n.tr("Duplicate")], ["Ctrl+M", I18n.tr("Make a link")], ["Ctrl+Shift+N", I18n.tr("New folder")],
            ["Ctrl+Alt+N", I18n.tr("New file")], ["Del", I18n.tr("Move to Trash")], ["Shift+Del", I18n.tr("Delete permanently…")], ["Ctrl+Z / Ctrl+Y", I18n.tr("Undo and redo")], ["Ctrl+Shift+C", I18n.tr("Copy path")], ["Alt+Enter", I18n.tr("Properties")] ] }
    ]
    Flickable {
        width: parent.width; height: Math.min(implicit, Math.max(120, root.height - 180))
        readonly property real implicit: flow.implicitHeight
        contentWidth: width; contentHeight: implicit
        clip: true; boundsBehavior: Flickable.StopAtBounds
        Flow {
            id: flow
            readonly property bool two: width > 560
            width: parent.width; spacing: Theme.s4
            Repeater {
                model: root.groups
                Column {
                    id: group
                    required property var modelData
                    width: flow.two ? (flow.width - flow.spacing) / 2 : flow.width
                    SectionLabel { width: parent.width; text: group.modelData.name }
                    Repeater {
                        model: group.modelData.keys
                        Item {
                            required property var modelData
                            width: group.width; height: 26
                            Text { id: keys; width: 126; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData[0]; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
                            Text { anchors { left: keys.right; right: parent.right; verticalCenter: parent.verticalCenter } text: parent.modelData[1]; elide: Text.ElideRight; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                        }
                    }
                }
            }
        }
    }
    buttons: [ TextButton { text: I18n.tr("Close"); on: true; onClicked: root.open = false } ]
}
