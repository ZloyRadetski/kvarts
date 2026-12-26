import QtQuick
import Kvarts 1.0

// One of a few, side by side in equal parts; a bright frame glides to the chosen one.
//     Segmented { options: [{ id: "balanced", text: "Balanced", icon: "…" }, …]; current: Power.profile
//                 onPicked: id => Power.setProfile(id) }
// A part with a glyph only says in `tip` (and `shortcut`) what it is. Keys: Tab to the switch, Left and Right along it.
// `name`: what the group is about, for those who hear the screen.
Surface {
    id: root
    property var options: []
    property string current: ""
    property string name: ""
    signal picked(string id)
    width: parent ? parent.width : 0
    implicitHeight: options.some(o => o.icon && o.text) ? 52 : Theme.ctlH + 6
    radius: Theme.rCtl
    color: Theme.well
    activeFocusOnTab: true
    Accessible.role: Accessible.Grouping
    Accessible.name: name
    function go(by) { const o = options[Math.max(0, Math.min(options.length - 1, at + by))]; if (o && o.id !== current) picked(o.id) }
    Keys.onLeftPressed: go(-1)
    Keys.onRightPressed: go(1)
    Corners { shown: root.activeFocus }
    readonly property int at: options.findIndex(o => o.id === current)
    readonly property var chosen: at >= 0 ? options[at] : null

    // what is written on a part; the plate has a copy of its own
    component Words: Column {
        property var option: null
        property color ink: Theme.dim
        property bool strong: false
        property real room: 0
        anchors.centerIn: parent; spacing: 3
        Icon { visible: !!(parent.option && parent.option.icon); anchors.horizontalCenter: parent.horizontalCenter
               name: parent.option && parent.option.icon || ""; size: 16; color: parent.ink }
        Text {
            visible: text !== ""
            anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, parent.room - 8); elide: Text.ElideRight
            text: parent.option && parent.option.text || ""; color: parent.ink
            font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: parent.strong ? Font.DemiBold : Font.Normal
        }
    }
    Row {
        id: row
        anchors.fill: parent; anchors.margins: 3
        Repeater {
            id: parts
            model: root.options
            Item {
                id: part
                required property var modelData
                required property int index
                width: row.width / Math.max(1, root.options.length); height: row.height
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.text || modelData.tip || ""
                Accessible.checked: index === root.at
                Accessible.onPressAction: root.picked(modelData.id)
                Tip { id: hint; item: part; text: part.modelData.tip || ""; shortcut: part.modelData.shortcut || ""; hovered: ma.containsMouse }
                Cut { anchors.fill: parent; size: Theme.rTag; fill: ma.pressed ? Theme.plate : ma.containsMouse ? Theme.raised : "transparent"
                            Behavior on fill { ColorAnimation { duration: Anim.fast } } }
                Words { option: part.modelData; room: part.width; ink: ma.containsMouse ? Theme.inkBright : Theme.dim
                        Behavior on ink { ColorAnimation { duration: Anim.fast } } }
                Press { down: ma.pressed; amount: 0.95 }
                MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onPressed: hint.dismiss(); onClicked: root.picked(part.modelData.id) }
            }
        }
    }
    // Above the parts, not under them: it covers the words it passes and shows the chosen ones, so nothing has to change
    // colour while it moves. `count` makes it look again once the parts exist: itemAt() itself does not notify.
    SlidePlate {
        id: plate
        host: root; item: root.at >= 0 && parts.count > root.at ? parts.itemAt(root.at) : null; snap: !root.visible
        radius: Theme.rTag; color: Theme.raised; border.width: 2; border.color: Theme.accent
        Words { option: root.chosen; room: plate.width; ink: Theme.inkBright; strong: true }
    }
}
