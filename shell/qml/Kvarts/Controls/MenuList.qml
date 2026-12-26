import Quickshell
import Quickshell.DBusMenu
import QtQuick
import Kvarts 1.0

// Renders a dbusmenu (tray item menu). Submenus expand inline. A switch of the program is a ticked box, one of several
// is the current row.
Column {
    id: root
    property var handle
    property int depth: 0
    signal done()
    width: 260

    QsMenuOpener { id: opener; menu: root.handle }

    Repeater {
        model: opener.children
        delegate: Column {
            id: row
            required property var modelData
            property bool expanded: false
            width: root.width

            Rectangle {   // separator
                visible: row.modelData.isSeparator
                width: parent.width - 16; x: 8; height: visible ? 9 : 0
                color: "transparent"
                Rectangle { anchors.centerIn: parent; width: parent.width; height: 1; color: Theme.line }
            }
            MenuRow {
                visible: !row.modelData.isSeparator
                width: parent.width; height: visible ? Theme.itemH : 0
                enabled: row.modelData.enabled
                indent: root.depth * 12
                text: row.modelData.text
                // QsMenuButtonType: 1 a check box, 2 a radio button
                checkable: row.modelData.buttonType === 1
                checked: checkable && row.modelData.checkState === Qt.Checked
                radio: row.modelData.buttonType === 2
                current: radio && row.modelData.checkState === Qt.Checked
                branch: !row.modelData.hasChildren ? 0 : row.expanded ? 2 : 1
                trail: row.modelData.hasChildren ? (row.expanded ? "−" : "+") : ""
                onClicked: {
                    if (row.modelData.hasChildren) row.expanded = !row.expanded
                    else { row.modelData.triggered(); root.done() }
                }
            }
            Loader {
                active: row.expanded && row.modelData.hasChildren
                visible: active          // an emptied Loader keeps its old height; a hidden one takes none in the Column
                width: parent.width
                source: "MenuList.qml"   // by file name: QML forbids static recursion
                onLoaded: { item.handle = row.modelData; item.depth = root.depth + 1; item.width = root.width; item.done.connect(root.done) }
            }
        }
    }
}
