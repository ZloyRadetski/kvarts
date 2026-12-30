import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The network applet: the icon; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.network." + key, fallback) }
    readonly property var net: Network.state
    readonly property var main: net.links.find(l => l.kind === "wifi" && !l.hotspot) || net.links.find(l => l.kind === "wired") || null
    function strength(s) { return s > 75 ? "excellent" : s > 50 ? "good" : s > 25 ? "ok" : "weak" }
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight
    Component.onCompleted: Network.use()

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        shown: part.net.available
        dim: !part.main
        icon: part.net.airplane ? "airplane-mode-symbolic"
            : part.net.links.some(l => l.hotspot) ? "network-wireless-hotspot-symbolic"
            : !part.main ? "network-wireless-offline-symbolic"
            : part.main.kind === "wired" ? "network-wired-symbolic"
            : "network-wireless-signal-" + part.strength(part.main.signal) + "-symbolic"
        tip: part.net.airplane ? I18n.tr("Airplane mode") : part.main ? part.main.name : I18n.tr("Not connected")
        tipSub: !part.main ? "" : [part.main.kind === "wifi" ? I18n.tr("Signal") + " " + part.main.signal + "%" : "", part.main.ip]
            .filter(s => !!s).join(" · ")
        contextRows: (part.net.wifi ? [{ text: part.net.wifi_enabled ? I18n.tr("Turn Wi-Fi off") : I18n.tr("Turn Wi-Fi on"),
                                  run: () => Network.setWifi(!part.net.wifi_enabled) }] : [])
            .concat([{ text: part.net.airplane ? I18n.tr("Turn airplane mode off") : I18n.tr("Turn airplane mode on"),
                       run: () => Network.setAirplane(!part.net.airplane) },
                     { sep: true },
                     { text: I18n.tr("Network settings…"), run: () => Shell.openSettings("wifi") }])
        onClicked: menu.toggle()
        onMiddleClicked: {
            const what = part.opt("middle", "settings")
            if (what === "wifi") Network.setWifi(!part.net.wifi_enabled)
            else if (what === "settings") Shell.openSettings("wifi")
        }
    }
    Timer { interval: 2000; repeat: true; triggeredOnStart: true; running: menu.open; onTriggered: Network.watch() }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 420)
        menuHeight: 420; fit: true
        title: I18n.tr("Networks")
        actions: Component {
            Row {
                spacing: 2
                // Wi-Fi on or off: the switch of the whole menu
                Row {
                    visible: part.net.wifi; spacing: 8; anchors.verticalCenter: parent.verticalCenter; rightPadding: 8
                    Text { text: "Wi-Fi"; anchors.verticalCenter: parent.verticalCenter; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
                    Toggle { anchors.verticalCenter: parent.verticalCenter; framed: true; name: "Wi-Fi"; checked: part.net.wifi_enabled; onToggled: on => Network.setWifi(on) }
                }
                AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Network settings…"); onClicked: { menu.open = false; Shell.openSettings("wifi") } }
            }
        }
        onOpenChanged: if (!open) Network.share("")
        content: Component { Popup {} }
    }
}
