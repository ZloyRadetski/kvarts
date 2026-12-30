import QtQuick
import Kvarts 1.0

// A row of a list that opens into its details: [lead] title / sub …… ACTION ›
// The action shows while the pointer is on the row (or always, `actionAlways`); a click elsewhere on it opens the details,
// which unfold under it. From the keyboard: Tab to the row, Enter or Space opens it, Tab again to its action. Put what is in front of the name into `lead`, the details are the children.
//     ExpandRow { title: n.ssid; sub: "Saved"; action: "Connect"; opened: open === n.key
//                 lead: Icon { … }; onAct: …; onExpand: …
//                 Text { text: "…" } }
Item {
    id: root
    property string title: ""
    property string sub: ""
    property string action: ""
    property bool actionAlways: false
    property bool opened: false
    property bool current: false         // what is in use now: its name is bright and a dot stands before the lead
    property alias lead: leadBox.data
    default property alias details: inner.data
    signal act()
    signal expand()
    width: parent ? parent.width : 0
    implicitHeight: line.height + box.height

    Cut {
        id: line
        width: parent.width; height: Theme.rowH; size: Theme.radius * Style.row.radius
        fill: (root.opened ? Style.row.on : hover.hovered ? Style.row.hover : Style.row).fill
        Behavior on fill { ColorAnimation { duration: Anim.fast } }
        HoverHandler { id: hover }
        Glide { on: hover.hovered; radius: line.size }
        HitArea {
            id: area
            anchors.fill: parent; gap: -1
            name: root.title; description: root.sub
            onClicked: root.expand()
        }
        Rectangle { visible: root.current; x: 2; anchors.verticalCenter: parent.verticalCenter; width: 2; height: 20; color: Theme.accent }
        Item { id: leadBox; x: 10; width: 24; height: 24; anchors.verticalCenter: parent.verticalCenter }
        Column {
            x: 44; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - x - (actBox.shown ? actBox.width + 8 : 0) - 30; spacing: 1
            Text { width: parent.width; elide: Text.ElideRight; text: root.title; color: Theme.inkBright
                   font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: root.current ? Font.DemiBold : Font.Normal }
            Text { width: parent.width; elide: Text.ElideRight; text: root.sub; visible: text !== ""; color: Theme.dim
                   font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
        }
        Item {
            id: actBox
            readonly property bool shown: root.action !== "" && (root.actionAlways || hover.hovered || root.opened || area.activeFocus || btn.activeFocus)
            anchors { right: parent.right; rightMargin: 30; verticalCenter: parent.verticalCenter }
            width: btn.implicitWidth; height: btn.implicitHeight
            opacity: shown ? 1 : 0; visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Anim.fast } }
            TextButton { id: btn; anchors.fill: parent; text: root.action; onClicked: root.act(); Accessible.description: root.title }
        }
        Text {
            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            text: "›"; rotation: root.opened ? 90 : 0; color: root.opened || hover.hovered ? Theme.inkBright : Theme.faint
            font.family: Theme.fontUi; font.pixelSize: 18
            Behavior on rotation { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
            Behavior on color { ColorAnimation { duration: Anim.fast } }
        }
    }
    Item {
        id: box
        y: line.height; width: parent.width; clip: true
        height: root.opened ? inner.implicitHeight + 14 : 0
        opacity: root.opened ? 1 : 0
        visible: height > 0
        Behavior on height { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
        Behavior on opacity { NumberAnimation { duration: Anim.appear } }
        Column { id: inner; x: 44; y: 6; width: parent.width - 54; spacing: 4 }
    }
}
