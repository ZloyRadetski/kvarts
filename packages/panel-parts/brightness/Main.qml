import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The battery and brightness applet: the icon; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.brightness." + key, fallback) }
    readonly property int step: opt("step", 5)
    // asked for at once, so that the list is there when the menu measures itself
    readonly property int screenCount: Brightness.displays.length
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    function time(seconds) {
        const h = Math.floor(seconds / 3600), m = Math.round(seconds % 3600 / 60)
        return h > 0 ? I18n.tr("%1 h %2 min").arg(h).arg(m) : I18n.tr("%1 min").arg(m)
    }
    readonly property string batteryState: !Power.hasBattery ? ""
        : Power.charging && Power.timeToFull > 0 ? I18n.tr("Full in %1").arg(time(Power.timeToFull))
        : !Power.onAC && Power.timeToEmpty > 0 ? I18n.tr("%1 left").arg(time(Power.timeToEmpty))
        : Power.onAC ? I18n.tr("Plugged in") : ""
    readonly property string batteryIcon: "battery-" + ("00" + Math.round(Power.percent / 10) * 10).slice(-3) + (Power.charging ? "-charging" : "") + "-symbolic"

    // the menu's height for what is in it now (a menu does not change size while it is up); the screen limits it
    function menuFit() {
        let h = Theme.headH + 22
        if (Power.hasBattery) h += 64 + 6
        if (Power.profiles.length) h += 30 + 52 + 6
        if (screenCount) h += 30 + screenCount * 46 + 6
        // night light: its label, the switch and the warmth
        return h + 30 + Theme.itemH + 10 + (Config.get("display.night.on", false) ? 52 : 0)
    }

    // the wheel turns every screen by the same step
    function turn(steps) { for (const d of Brightness.displays) Brightness.set(d.id, d.percent + steps * part.step) }

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        icon: Power.hasBattery ? part.batteryIcon : "video-display-brightness-symbolic"
        text: Power.hasBattery && part.opt("percent", true) ? String(Power.percent) : ""
        tip: Power.hasBattery ? I18n.tr("Battery") + ": " + Power.percent + "%" : I18n.tr("Brightness")
        tipSub: part.batteryState
        contextRows: [{ text: Config.get("display.night.on", false) ? I18n.tr("Turn night light off") : I18n.tr("Turn night light on"),
                        run: () => Config.set("display.night.on", !Config.get("display.night.on", false)) },
                      { text: I18n.tr("Display settings…"), run: () => Shell.openSettings("displays") }]
        onClicked: { if (!menu.open) { menu.menuHeight = part.menuFit(); Brightness.refresh() } menu.toggle() }
        onWheel: steps => { if (part.opt("wheel", true)) part.turn(steps) }
    }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 380)
        menuHeight: 420      // set on opening, see menuFit()
        title: Power.hasBattery ? I18n.tr("Battery and brightness") : I18n.tr("Brightness")
        actions: Component { AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Display settings…"); onClicked: { menu.open = false; Shell.openSettings("displays") } } }
        content: Component { Popup { step: part.step; batteryState: part.batteryState; batteryIcon: part.batteryIcon } }
    }
}
