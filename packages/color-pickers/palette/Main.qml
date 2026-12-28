import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A small window of ready colours: one click takes one. The exact colour is typed or taken from the screen.
Column {
    id: root
    property var picker
    // a narrower window than the usual one
    readonly property real preferredWidth: picker.size === "small" ? 272 : picker.size === "large" ? 360 : 300
    spacing: 8

    // greys first, then twelve hues from light to dark: [saturation, brightness]
    readonly property var shades: [[0.3, 1], [0.6, 1], [0.9, 0.95], [0.9, 0.7], [0.9, 0.45]]
    function two(x) { return Math.round(x * 255).toString(16).padStart(2, "0") }
    function hex(h, s, v) { const c = Qt.hsva(h, s, v, 1); return "#" + two(c.r) + two(c.g) + two(c.b) }
    readonly property var cells: {
        const out = []
        for (let i = 0; i < 12; i++) out.push(hex(0, 0, 1 - i / 11))
        for (const [s, v] of shades) for (let i = 0; i < 12; i++) out.push(hex(i / 12, s, v))
        return out
    }

    Grid {
        id: grid
        columns: 12
        readonly property real cell: root.width / columns
        // the arrows take the neighbouring colour
        activeFocusOnTab: true
        function step(by) {
            const at = root.cells.indexOf(root.picker.hex.slice(0, 7))
            const to = at < 0 ? 0 : at + by
            if (to >= 0 && to < root.cells.length) root.picker.choose(root.cells[to])
        }
        Keys.onLeftPressed: step(-1)
        Keys.onRightPressed: step(1)
        Keys.onUpPressed: step(-columns)
        Keys.onDownPressed: step(columns)
        Repeater {
            model: root.cells
            // the whole pitch takes the click, the colour leaves a gap around itself
            delegate: Item {
                required property string modelData
                readonly property bool on: root.picker.hex.slice(0, 7) === modelData
                width: grid.cell; height: grid.cell
                Rectangle {
                    anchors.fill: parent; anchors.margins: 1
                    color: parent.modelData
                    border.width: parent.on ? 2 : 0; border.color: "white"     // data: the mark, seen over any colour
                    Rectangle { visible: parent.parent.on; anchors.fill: parent; anchors.margins: 2; color: "transparent"; border.color: "black" }     // data: the mark, seen over any colour
                    Corners { shown: parent.parent.on && grid.activeFocus; gap: 1 }
                }
                MouseArea { anchors.fill: parent; onClicked: root.picker.choose(parent.modelData) }
            }
        }
    }
    PickerStrip { width: parent.width; picker: root.picker; channel: "alpha"; visible: root.picker.alpha }
    Row {
        width: parent.width; spacing: 6
        Field {
            id: typed
            width: parent.width - (notation.visible ? notation.width + parent.spacing : 0)
            readonly property string now: root.picker.text
            onNowChanged: text = now
            Component.onCompleted: text = now
            onAccepted: if (!root.picker.enter(text)) text = now
        }
        // one button instead of the tabs: each click is the next notation
        TextButton { id: notation; visible: root.picker.formats.length > 1; text: root.picker.notation.toUpperCase(); onClicked: root.picker.nextFormat() }
    }
    Row {
        spacing: 6
        TextButton { visible: root.picker.eyedropper; text: I18n.tr("Eyedropper"); enabled: !root.picker.picking; onClicked: root.picker.pickScreen() }
        TextButton { text: I18n.tr("Copy"); onClicked: root.picker.copy() }
    }
    PickerSwatches { width: parent.width; picker: root.picker; columns: 12 }
}
