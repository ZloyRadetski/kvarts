import QtQuick
import Kvarts 1.0

// The box of something that is ticked. It is only drawn here: the row it stands in is what is pressed.
//     CheckBox { checked: row.checked }
Cut {
    id: root
    property bool checked: false
    readonly property var now: checked ? Style.check.on : Style.check
    width: Style.check.size; height: width
    size: Theme.radius * Style.check.radius
    fill: now.fill; line: now.line; lineWidth: 1
    Icon { visible: root.checked; anchors.centerIn: parent; size: root.width; name: "object-select"; color: root.now.mark }
}
