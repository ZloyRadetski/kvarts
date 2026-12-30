import QtQuick
import Kvarts 1.0

// Something that is on or off, as a large tile: an icon, a name and its state in words; the whole of it clicks. `more`: an
// arrow at the end that leads to the rest of it (`opened()`), the right button does the same. For one row of a list: SwitchRow.
// `plated`: only the plate of the icon lights up, not the whole tile.
//     SwitchTile { text: "Bluetooth"; sub: "Headphones"; icon: "network-bluetooth-symbolic"; checked: true; more: true
//                  onToggled: on => Bluetooth.setPowered(on); onOpened: … }
Item {
    id: root
    property string text: ""
    property string sub: checked ? I18n.tr("On") : I18n.tr("Off")
    property string icon: ""
    property string fallback: ""
    property bool checked: false
    property bool more: false
    property bool plated: false
    signal toggled(bool on)
    signal opened()
    readonly property var look: checked && !plated ? Style.button.on : ma.pressed ? Style.button.press : ma.hovered ? Style.button.hover : Style.button
    implicitWidth: 180; implicitHeight: 60
    opacity: enabled ? 1 : Style.button.off.opacity

    Cut {
        id: plate
        anchors.fill: parent
        size: Theme.radius * Style.button.radius; fill: root.look.fill; line: root.look.line
        Behavior on fill { ColorAnimation { duration: Anim.change } }
        Glide { on: ma.hovered && root.enabled; radius: plate.size }
    }
    Press { target: root; down: ma.pressed; amount: 0.97 }
    HitArea {
        id: ma
        anchors.fill: parent; name: root.text; description: root.sub; checkable: true; checked: root.checked
        acceptedButtons: root.more ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
        onClicked: root.toggled(!root.checked)
        onRightClicked: root.opened()
    }
    Cut {
        id: lamp
        visible: root.plated
        x: 12; width: 40; height: 40; anchors.verticalCenter: parent.verticalCenter; size: Theme.rTile
        fill: root.checked ? Style.button.on.fill : Theme.raised
        Behavior on fill { ColorAnimation { duration: Anim.change } }
    }
    Icon { id: sign; x: root.plated ? 22 : 18; anchors.verticalCenter: parent.verticalCenter; name: root.icon; fallback: root.fallback; size: 20; color: root.plated && root.checked ? Style.button.on.text : root.look.text }
    Column {
        anchors { left: sign.right; leftMargin: root.plated ? 20 : 12; right: parent.right; rightMargin: root.more ? 44 : Theme.s3; verticalCenter: parent.verticalCenter }
        spacing: 1
        Text { width: parent.width; elide: Text.ElideRight; text: root.text; textFormat: Text.PlainText; color: root.look.text
               font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold }
        Text { visible: text !== ""; width: parent.width; elide: Text.ElideRight; text: root.sub; textFormat: Text.PlainText; color: root.look.text
               opacity: 0.85; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
    }
    Item {
        visible: root.more
        anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
        width: 32; height: 32
        Cut { anchors.fill: parent; size: Theme.radius * Style.button.radius; fill: Qt.alpha(root.look.text, go.pressed ? 0.24 : go.hovered ? 0.14 : 0)
              Behavior on fill { ColorAnimation { duration: Anim.fast } } }
        Icon { anchors.centerIn: parent; name: "go-next-symbolic"; size: 16; color: root.look.text }
        Press { down: go.pressed }
        HitArea { id: go; anchors.fill: parent; name: I18n.tr("Details"); description: root.text; onClicked: root.opened() }
    }
}
