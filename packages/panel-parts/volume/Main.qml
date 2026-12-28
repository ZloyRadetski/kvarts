import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The volume applet: the icon; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.volume." + key, fallback) }
    readonly property real step: opt("step", 5) / 100
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    // the menu's height for what is in it now (a menu does not change size while it is up); the screen limits it
    function menuFit() {
        const on = k => part.opt(k, true)
        // header, margins, the main level; every section is its label (24 + 2 × 6 spacing) and its rows
        let h = Theme.headH + 22 + Theme.levelH
        if (on("apps") && Audio.streams.length) h += 36 + Audio.streams.length * 46
        if (on("outputs") && Audio.sinks.length > 1) h += 36 + Audio.sinks.length * (Theme.itemH + 2)
        if (on("inputs") && Audio.micAvailable) h += 36 + 46 + (Audio.sources.length > 1 ? Audio.sources.length * (Theme.itemH + 2) : 0)
        return h
    }
    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        shown: Audio.available
        icon: Audio.icon
        dim: Audio.muted
        text: part.opt("percent", false) ? String(Math.round(Audio.volume * 100)) : ""
        tip: I18n.tr("Sound") + ": " + (Audio.muted ? I18n.tr("muted") : Math.round(Audio.volume * 100) + "%")
        tipSub: { const s = Audio.sinks.find(s => s.isDefault); return s ? s.description : "" }
        contextRows: Audio.sinks.map(s => ({ text: s.description, current: s.isDefault, run: () => Audio.setDefaultSink(s.name) }))
            .concat([{ sep: true },
                     { text: Audio.muted ? I18n.tr("Unmute") : I18n.tr("Mute"), run: () => Audio.toggleMute() }],
                    Audio.micAvailable ? [{ text: Audio.micMuted ? I18n.tr("Unmute the microphone") : I18n.tr("Mute the microphone"), run: () => Audio.toggleMicMute() }] : [],
                    [{ text: I18n.tr("Sound settings…"), run: () => Shell.openSettings("sound") }])
        onClicked: { if (!menu.open) menu.menuHeight = part.menuFit(); menu.toggle() }
        onMiddleClicked: {
            const what = part.opt("middle", "mute")
            if (what === "mute") Audio.toggleMute()
            else if (what === "settings") Shell.openSettings("sound")
        }
        onWheel: steps => { if (part.opt("wheel", true)) Audio.changeVolume(steps * part.step) }
    }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 420)
        menuHeight: 420      // set on opening, see menuFit()
        title: I18n.tr("Sound")
        actions: Component { AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Sound settings…"); onClicked: { menu.open = false; Shell.openSettings("sound") } } }
        content: Component { Popup { step: part.step } }
    }
}
