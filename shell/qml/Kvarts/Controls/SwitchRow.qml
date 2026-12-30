import QtQuick
import Kvarts 1.0

// A setting that is on or off: its name (and a quieter line) at the left, the switch at the right; the whole row clicks.
//     SwitchRow { text: "Do not disturb"; checked: Notifications.dnd; onToggled: on => Notifications.setDnd(on) }
Surface {
    id: root
    property string text: ""
    property string sub: ""
    property string icon: ""
    property bool checked: false
    signal toggled(bool on)
    width: parent ? parent.width : 0
    implicitHeight: sub !== "" ? Math.max(Theme.rowH, names.implicitHeight + 12) : Theme.itemH + 4
    radius: Theme.radius * Style.row.radius; border.width: 0
    color: (ma.pressed ? Style.row.press : ma.containsMouse ? Style.row.hover : Style.row).fill
    Behavior on color { ColorAnimation { duration: Anim.fast } }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: root.toggled(!root.checked) }
    Glide { on: ma.containsMouse && root.enabled; radius: root.radius }
    Icon { id: ic; visible: root.icon !== ""; x: 10; anchors.verticalCenter: parent.verticalCenter; name: root.icon
           color: root.checked ? Theme.inkBright : Theme.dim; Behavior on color { ColorAnimation { duration: Anim.change } } }
    Column {
        id: names
        x: root.icon !== "" ? 38 : 10; anchors.verticalCenter: parent.verticalCenter
        width: parent.width - x - sw.width - 22; spacing: 1
        Text { width: parent.width; elide: Text.ElideRight; text: root.text; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
        Text { width: parent.width; elide: Text.ElideRight; wrapMode: Text.Wrap; maximumLineCount: 2; text: root.sub; visible: text !== ""; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
    }
    Toggle { id: sw; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } checked: root.checked; framed: true; name: root.text; description: root.sub; onToggled: on => root.toggled(on) }
}
