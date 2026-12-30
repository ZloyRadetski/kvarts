import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The Bluetooth applet: the icon; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.bluetooth." + key, fallback) }
    readonly property var bt: Bluetooth.state
    readonly property var connected: bt.devices.filter(d => d.connected)
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight
    Component.onCompleted: Bluetooth.use()

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        shown: part.bt.available
        dim: !part.bt.powered
        icon: !part.bt.powered ? "network-bluetooth-inactive-symbolic" : "network-bluetooth-activated-symbolic"
        tip: !part.bt.powered ? I18n.tr("Bluetooth is off")
           : part.connected.length ? part.connected.map(d => d.name).join(", ") : I18n.tr("Not connected")
        tipSub: part.connected.filter(d => d.battery !== null).map(d => d.name + " " + d.battery + "%").join(" · ")
        contextRows: [{ text: part.bt.powered ? I18n.tr("Turn Bluetooth off") : I18n.tr("Turn Bluetooth on"),
                        run: () => Bluetooth.setPowered(!part.bt.powered) },
                      { sep: true },
                      { text: I18n.tr("Bluetooth settings…"), run: () => Shell.openSettings("bluetooth") }]
        onClicked: menu.toggle()
        onMiddleClicked: {
            const what = part.opt("middle", "settings")
            if (what === "power") Bluetooth.setPowered(!part.bt.powered)
            else if (what === "settings") Shell.openSettings("bluetooth")
        }
    }
    Timer { interval: 2000; repeat: true; triggeredOnStart: true; running: menu.open; onTriggered: Bluetooth.watch() }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 400)
        menuHeight: 420; fit: true
        title: "Bluetooth"
        actions: Component {
            Row {
                spacing: 2
                Toggle { framed: true; name: "Bluetooth"; visible: part.bt.available; anchors.verticalCenter: parent.verticalCenter; checked: part.bt.powered; onToggled: on => Bluetooth.setPowered(on) }
                Item { width: 8; height: 1 }
                AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Bluetooth settings…"); onClicked: { menu.open = false; Shell.openSettings("bluetooth") } }
            }
        }
        onOpenChanged: if (!open && part.bt.scanning) Bluetooth.scan(false)
        content: Component { Popup {} }
    }
}
