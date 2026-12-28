import QtQuick

// The grey squares behind a colour that is not opaque
Item {
    id: root
    property int cell: 6
    clip: true
    Rectangle { anchors.fill: parent; color: "#ffffff" }   // data: the usual white and grey behind a see-through colour
    Repeater {
        model: (root.visible && root.width > 0 && root.height > 0) ? Math.ceil(root.width / root.cell) * Math.ceil(root.height / root.cell) : 0
        delegate: Rectangle {
            required property int index
            readonly property int cols: Math.max(1, Math.ceil(root.width / root.cell))
            x: (index % cols) * root.cell; y: Math.floor(index / cols) * root.cell
            width: root.cell; height: root.cell
            color: "#b0b0b0"     // data: as above
            visible: (index % cols + Math.floor(index / cols)) % 2 === 1
        }
    }
}
