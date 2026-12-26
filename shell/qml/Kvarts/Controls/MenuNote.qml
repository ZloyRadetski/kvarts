import QtQuick
import Kvarts 1.0

// What a menu says when it has nothing to list: a faint icon over a line of text, in the middle.
//     MenuNote { icon: "network-wireless-offline-symbolic"; text: "Wi-Fi is off" }
Item {
    id: root
    property string text: ""
    property string icon: ""
    width: parent ? parent.width : 0
    implicitHeight: col.implicitHeight + 28
    Column {
        id: col; anchors.centerIn: parent; width: parent.width - 24; spacing: 8
        Icon { visible: root.icon !== ""; anchors.horizontalCenter: parent.horizontalCenter; name: root.icon; size: 28; color: Theme.faint }
        Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; text: root.text
               color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    }
}
