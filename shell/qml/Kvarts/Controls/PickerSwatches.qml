import QtQuick
import Kvarts 1.0
import "colors.js" as Colors

// The ready colours of the colour picker: theme (or the asker's), the user's own, the recent ones.
// `picker` is the ColorModel, `columns` the colours in a row.
// Tab goes from group to group, the arrows move within one, Enter or Space takes the colour.
Column {
    id: root
    property var picker
    property int columns: 8
    spacing: 8
    visible: picker.swatches.length > 0
    Repeater {
        model: root.picker.swatches
        delegate: Column {
            id: group
            required property var modelData
            width: root.width
            spacing: 3
            property int cursor: 0       // the swatch of the group that Tab comes to
            function go(to) {
                if (to < 0 || to >= modelData.colors.length) return
                cursor = to
                cells.itemAt(to).forceActiveFocus(Qt.TabFocusReason)
            }
            Text { text: group.modelData.title; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase }
            Flow {
                width: parent.width; spacing: 3
                Repeater {
                    id: cells
                    model: group.modelData.colors
                    delegate: Surface {
                        id: cell
                        required property string modelData
                        required property int index
                        function forceActiveFocus(reason) { hit.forceActiveFocus(reason) }
                        width: (root.width - 3 * (root.columns - 1)) / root.columns; height: 24; radius: Theme.rToggle
                        color: Colors.qml(modelData) || "transparent"; border.color: Theme.faint
                        HitArea {
                            id: hit
                            anchors.fill: parent; gap: 1
                            name: cell.modelData
                            tabFocus: cell.index === group.cursor
                            onClicked: root.picker.choose(cell.modelData)
                            Keys.onLeftPressed: group.go(cell.index - 1)
                            Keys.onRightPressed: group.go(cell.index + 1)
                            Keys.onUpPressed: group.go(cell.index - root.columns)
                            Keys.onDownPressed: group.go(cell.index + root.columns)
                        }
                    }
                }
            }
        }
    }
}
