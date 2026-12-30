import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Paired Bluetooth devices, connected ones first. A click connects or lets go; the scale is the charge a device tells.
Item {
    id: root
    readonly property int cols: 13
    readonly property int rows: 9
    readonly property int minCols: 9
    readonly property int minRows: 5
    readonly property bool front: true
    readonly property bool freeResize: true
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property var bt: preview ? ({ available: true, powered: true, devices: [
        { address: "1", name: I18n.tr("Headphones"), connected: true, icon: "audio-headphones", battery: 80 },
        { address: "2", name: I18n.tr("Mouse"), connected: true, icon: "input-mouse", battery: 55 },
        { address: "3", name: I18n.tr("Keyboard"), paired: true, connected: false, icon: "input-keyboard" }] }) : Bluetooth.state
    readonly property var mine: (bt.devices || []).filter(d => d.paired || d.connected)
    Component.onCompleted: if (!preview) Bluetooth.use()
    property string gone: ""             // the device let go of last

    WidgetCard {
        id: card
        anchors.fill: parent
        title: I18n.tr("Devices")
        note: root.bt.available && root.bt.powered ? root.mine.filter(d => d.connected).length + "/" + root.mine.length : ""
    }
    ListView {
        id: list
        anchors { fill: parent; margins: card.pad - 8; topMargin: card.bodyY - 4 }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        model: root.bt.powered ? root.mine.length : 0          // by number: a new state must not rebuild the rows
        delegate: MenuRow {
            id: row
            required property int index
            readonly property var dev: root.mine[index] || ({})
            readonly property bool told: dev.battery !== undefined && dev.battery !== null
            width: list.width
            text: dev.name || dev.address || ""
            sub: dev.busy ? I18n.tr("One moment…") : dev.connected ? I18n.tr("Connected") : I18n.tr("Not connected")
            trail: told ? dev.battery + " %" : ""
            fg: dev.connected ? Theme.inkBright : Theme.dim
            enabled: !dev.busy
            onClicked: {
                if (!dev.connected) { notice.dismiss(); Bluetooth.connectTo(dev.address); return }
                // one click lets go of a mouse or headphones in use: offered back
                root.gone = dev.address
                Bluetooth.disconnect(dev.address)
                notice.say(I18n.tr("Disconnected"), I18n.tr("Connect"))
            }
            Icon { anchors.centerIn: parent; name: row.dev.icon ? row.dev.icon + "-symbolic" : "bluetooth-symbolic"; fallback: "bluetooth-symbolic"; size: 18; color: row.fg }
            TickScale {
                parent: row               // what is written into a MenuRow goes into its icon place
                visible: row.told && row.width >= 260      // the name goes first
                anchors { right: parent.right; rightMargin: 58; verticalCenter: parent.verticalCenter }
                width: Math.min(60, row.width * 0.2); height: 10; gap: 5
                value: row.told ? row.dev.battery / 100 : 0
                color: row.told && row.dev.battery <= 15 ? Theme.red : Theme.accent
            }
        }
    }
    Column {
        anchors.centerIn: list; width: list.width; spacing: 10; visible: list.count === 0
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
            text: !root.bt.available ? I18n.tr("No Bluetooth here") : !root.bt.powered ? I18n.tr("Bluetooth is off") : I18n.tr("No paired devices")
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        TextButton { anchors.horizontalCenter: parent.horizontalCenter; visible: root.bt.available && !root.bt.powered; text: I18n.tr("Turn on"); onClicked: Bluetooth.setPowered(true) }
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 6 }
        onActed: Bluetooth.connectTo(root.gone)
    }
}
