import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the quick settings. Its picture is the clock in grain; then the tiles and the levels. The arrow of a tile opens the menu of that applet in its place.
Item {
    id: root
    property string tiles: ""
    property string page: ""
    property string netIcon: ""
    property var link: null
    signal opened(string page)
    signal gone()
    implicitHeight: page === "" ? main.implicitHeight : inner.implicitHeight

    // another applet's own menu is used as it is, if that applet is installed
    function menuOf(id) { const url = String(Config.get("parts." + id, "")); return url ? url.replace(/[^/]*$/, "Popup.qml") : "" }
    function details(id, settings) { if (menuOf(id)) opened(id); else { gone(); Shell.openSettings(settings) } }

    readonly property Component hero: page === "" ? time : inner.item ? inner.item.hero || null : null
    Component {
        id: time
        Item {
            implicitHeight: Theme.headH + digits.implicitHeight + 60
            function play() { digits.play() }
            property date now: new Date()
            readonly property bool h24: Config.get("general.clock24", true)
            Timer { interval: 1000; repeat: true; running: true; onTriggered: { const d = new Date(); if (d.getMinutes() !== parent.now.getMinutes()) parent.now = d } }
            GrainDigits { id: digits; anchors.horizontalCenter: parent.horizontalCenter; y: Theme.headH + Theme.s2; dot: Math.floor((parent.width - 2 * (Theme.s3 + Theme.s1)) / 27)
                          text: Qt.formatDateTime(parent.now, parent.h24 ? "HH:mm" : "h:mm AP").replace(/[^0-9:]/g, "")
                          Accessible.role: Accessible.StaticText; Accessible.name: Qt.formatDateTime(parent.now, parent.h24 ? "HH:mm" : "h:mm AP") }
            Text { anchors { left: parent.left; leftMargin: Theme.s3 + Theme.s1; bottom: parent.bottom; bottomMargin: Theme.s3 } color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                   readonly property string said: parent.now.toLocaleDateString(Qt.locale(I18n.lang), "dddd, d MMMM"); text: said.charAt(0).toUpperCase() + said.slice(1) }
            Text { visible: Power.hasBattery; anchors { right: parent.right; rightMargin: Theme.s3 + Theme.s1; bottom: parent.bottom; bottomMargin: Theme.s3 }
                   text: I18n.tr("Battery") + " " + Math.round(Power.percent) + " %"; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
        }
    }

    readonly property var net: Network.state
    readonly property var bt: Bluetooth.state
    readonly property var devices: bt.devices.filter(d => d.connected)
    readonly property bool night: Config.get("display.night.on", false)
    function said(on) { return on ? I18n.tr("On") : I18n.tr("Off") }
    function profile(p) { return p === "performance" ? I18n.tr("Performance") : p === "balanced" ? I18n.tr("Balanced") : I18n.tr("Power saver") }

    MenuColumn {
        id: main
        visible: root.page === ""
        width: parent.width; spacing: 10
        Flow {
            id: grid
            width: parent.width; spacing: 8; bottomPadding: 4
            Repeater {
                id: rep
                model: root.tiles ? root.tiles.split(",") : []
                SwitchTile {
                    plated: true; height: 66
                    required property string modelData; required property int index
                    width: index === rep.count - 1 && index % 2 === 0 ? grid.width : Math.floor((grid.width - grid.spacing) / 2)     // the odd one out takes the whole row
                    more: modelData === "network" || modelData === "bluetooth"
                    text: ({ network: root.net.wifi ? "Wi-Fi" : I18n.tr("Network"), bluetooth: "Bluetooth", dnd: I18n.tr("Do not disturb"), night: I18n.tr("Night light"), dark: I18n.tr("Dark look"),
                             awake: I18n.tr("Keep awake"), profile: I18n.tr("Power profile"), airplane: I18n.tr("Airplane mode"), mic: I18n.tr("Microphone") })[modelData]
                    icon: ({ network: root.netIcon, bluetooth: root.bt.powered ? "network-bluetooth-activated-symbolic" : "network-bluetooth-inactive-symbolic",
                             dnd: checked ? "notifications-disabled-symbolic" : "notifications-symbolic", night: "night-light-symbolic", dark: "system-suspend-symbolic",
                             awake: checked ? "system-suspend-inhibited-symbolic" : "system-suspend-uninhibited-symbolic",
                             profile: "power-profile-" + (Power.profile || "balanced") + "-symbolic", airplane: "airplane-mode-symbolic",
                             mic: Audio.micMuted ? "microphone-sensitivity-muted-symbolic" : "audio-input-microphone-symbolic" })[modelData]
                    checked: modelData === "network" ? (root.net.wifi ? root.net.wifi_enabled : root.link !== null) : modelData === "bluetooth" ? root.bt.powered
                           : modelData === "dnd" ? Notifications.dnd : modelData === "night" ? root.night : modelData === "dark" ? !Theme.light : modelData === "awake" ? Session.stayAwake !== ""
                           : modelData === "profile" ? Power.profile !== "balanced" : modelData === "airplane" ? root.net.airplane : !Audio.micMuted
                    sub: modelData === "network" ? (root.link ? root.link.name : checked ? I18n.tr("Not connected") : root.said(false))
                       : modelData === "bluetooth" ? (root.devices.length ? root.devices.map(d => d.name).join(", ") : root.said(checked))
                       : modelData === "profile" ? root.profile(Power.profile) : root.said(checked)
                    onOpened: if (more) root.details(modelData, modelData === "network" ? "wifi" : "bluetooth")
                    onToggled: on => {
                        if (modelData === "network") { if (root.net.wifi) Network.setWifi(on); else opened() }
                        else if (modelData === "bluetooth") Bluetooth.setPowered(on)
                        else if (modelData === "dnd") Notifications.setDnd(on)
                        else if (modelData === "night") Config.set("display.night.on", on)
                        else if (modelData === "dark") Config.set("theme.mode", on ? "dark" : "light")
                        else if (modelData === "awake") Session.setStayAwake(on ? "screen" : "")
                        else if (modelData === "airplane") Network.setAirplane(on)
                        else if (modelData === "mic") Audio.toggleMicMute()
                        else Power.setProfile(Power.profiles[(Power.profiles.indexOf(Power.profile) + 1) % Power.profiles.length])
                    }
                }
            }
        }
        GrainLevel {
            visible: Audio.available
            readonly property var sink: Audio.sinks.find(s => s.isDefault) || null
            named: true; text: sink ? sink.description : I18n.tr("Sound")
            value: Audio.volume; dim: Audio.muted; icon: Audio.icon
            onMoved: v => Audio.setVolume(v)
            onIconClicked: Audio.toggleMute()
        }
        Repeater {
            // by count: the list is rebuilt on every change, and a slider must survive being dragged
            model: Brightness.displays.length
            GrainLevel {
                required property int index
                readonly property var d: Brightness.displays[index] || ({ id: "", name: "", percent: 0 })
                named: true; iconClicks: false
                text: d.name || I18n.tr("Built-in screen"); icon: "video-display-brightness-symbolic"
                value: d.percent / 100
                onMoved: v => Brightness.set(d.id, v * 100)
            }
        }
    }
    Loader { id: inner; width: parent.width; active: root.page !== ""; source: active ? root.menuOf(root.page) : "" }
}
