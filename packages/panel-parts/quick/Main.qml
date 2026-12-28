import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Quick settings: the network, the sound and the battery in one button; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.quick." + key, fallback) }
    readonly property var net: Network.state
    readonly property var main: net.links.find(l => l.kind === "wifi" && !l.hotspot) || net.links.find(l => l.kind === "wired") || null
    function strength(s) { return s > 75 ? "excellent" : s > 50 ? "good" : s > 25 ? "ok" : "weak" }
    readonly property string netIcon: net.airplane ? "airplane-mode-symbolic" : !main ? "network-wireless-offline-symbolic"
        : main.kind === "wired" ? "network-wired-symbolic" : "network-wireless-signal-" + strength(main.signal) + "-symbolic"
    readonly property string batteryIcon: "battery-" + ("00" + Math.round(Power.percent / 10) * 10).slice(-3) + (Power.charging ? "-charging" : "") + "-symbolic"
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight
    Component.onCompleted: { Network.use(); Bluetooth.use() }

    // which tiles there are, in this order; a string, so that it changes only when they do
    readonly property string tiles: ["network", "bluetooth", "dnd", "dark", "night", "awake", "profile", "airplane", "mic"].filter(t =>
        opt(t, t !== "airplane" && t !== "mic") && (t === "network" ? net.available : t === "bluetooth" ? Bluetooth.state.available
        : t === "dark" ? Theme.both : t === "profile" ? Power.profiles.length > 0 : t === "airplane" ? net.available : t === "mic" ? Audio.micAvailable : true)).join(",")
    readonly property int levels: (Audio.available ? 1 : 0) + Brightness.displays.length
    // a menu does not change size while it is up, and the lists of networks and devices open in the same one
    function menuFit() {
        const rows = Math.ceil((tiles ? tiles.split(",").length : 0) / 2)
        return Math.max(440, Theme.headH + 26 + rows * 68 + levels * (Theme.levelH + 6) + 8)
    }

    // a computer with none of them still needs something to press
    readonly property bool bare: !net.available && !Audio.available && !Power.hasBattery

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        filled: part.opt("filled", true)
        icons: [part.net.available ? part.netIcon : "", Audio.available ? Audio.icon : "", Power.hasBattery ? part.batteryIcon : ""].filter(i => i !== "").concat(part.bare ? ["preferences-system-symbolic"] : [])
        tip: I18n.tr("Quick settings")
        tipSub: [part.main ? part.main.name : "", Audio.available ? I18n.tr("Sound") + " " + Math.round(Audio.volume * 100) + "%" : "",
                 Power.hasBattery ? I18n.tr("Battery") + " " + Power.percent + "%" : ""].filter(s => s !== "").join(" · ")
        contextRows: [{ text: Audio.muted ? I18n.tr("Unmute") : I18n.tr("Mute"), run: () => Audio.toggleMute() },
                      { sep: true }, { text: I18n.tr("Settings…"), run: () => Shell.openSettings("") }]
        onClicked: { if (!menu.open) { Brightness.refresh(); menu.page = ""; menu.menuHeight = part.menuFit() } menu.toggle() }
        onMiddleClicked: Audio.toggleMute()
        onWheel: steps => Audio.changeVolume(steps * 0.05)
    }
    Timer { interval: 2000; repeat: true; triggeredOnStart: true; running: menu.open && menu.page === "network"; onTriggered: Network.watch() }
    Timer { interval: 2000; repeat: true; triggeredOnStart: true; running: menu.open && menu.page === "bluetooth"; onTriggered: Bluetooth.watch() }
    PanelPopup {
        id: menu
        property string page: ""        // "" = the tiles, or the applet whose menu lies open here
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 420)
        menuHeight: 440      // set on opening, see menuFit()
        title: page === "network" ? I18n.tr("Networks") : page === "bluetooth" ? "Bluetooth" : I18n.tr("Quick settings")
        inner: page !== ""
        onBack: page = ""
        onOpenChanged: if (!open) { Network.share(""); if (Bluetooth.state.scanning) Bluetooth.scan(false) }
        actions: Component {
            Row {
                spacing: 2
                function go(run) { menu.open = false; run() }
                AppletButton { bar: ({ slot: 34, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Settings…"); onClicked: parent.go(() => Shell.openSettings(menu.page === "network" ? "wifi" : menu.page)) }
                AppletButton { shown: menu.page === ""; bar: ({ slot: 34, vertical: false }); icon: "system-lock-screen-symbolic"; tip: I18n.tr("Lock"); onClicked: parent.go(() => Session.lock()) }
                AppletButton { shown: menu.page === ""; bar: ({ slot: 34, vertical: false }); icon: "system-shutdown-symbolic"; tip: I18n.tr("Power"); onClicked: parent.go(() => Shell.open("session_menu")) }
            }
        }
        content: Component {
            Popup { tiles: part.tiles; page: menu.page; netIcon: part.netIcon; link: part.main; onOpened: p => menu.page = p; onGone: menu.open = false }
        }
    }
}
