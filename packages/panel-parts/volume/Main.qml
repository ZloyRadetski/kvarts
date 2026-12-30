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
                    [{ text: I18n.tr("Open Equalizer…"), run: () => Audio.openEqualizer() },
                     { text: I18n.tr("Sound settings…"), run: () => Shell.openSettings("sound") }])
        onClicked: menu.toggle()
        onMiddleClicked: {
            const what = part.opt("middle", "mute")
            if (what === "mute") Audio.toggleMute()
            else if (what === "settings") Shell.openSettings("sound")
        }
        onWheel: steps => { if (part.opt("wheel", true)) Audio.changeVolume(steps * part.step) }
    }
    // asked once before the menu opens, so that its height has room for the equalizer
    HoverHandler { onHoveredChanged: if (hovered && !Audio.equalizer.presets.length && part.opt("equalizer", true)) Audio.refreshEqualizer() }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 420)
        menuHeight: 360; fit: true
        title: I18n.tr("Sound")
        actions: Component { AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; tip: I18n.tr("Sound settings…"); onClicked: { menu.open = false; Shell.openSettings("sound") } } }
        content: Component { Popup { step: part.step } }
    }
}
