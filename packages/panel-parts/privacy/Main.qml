import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The privacy center: stands on the panel only while the screen, the microphone or the camera is in use.
// Its menu (Popup.qml) says by whom.
Item {
    id: part
    property var bar
    readonly property var names: Privacy.shares.map(c => Privacy.appName(c.app))
        .concat(Privacy.microphones.concat(Privacy.cameras).map(u => Privacy.appName(u.app, u.name))).filter((n, i, all) => all.indexOf(n) === i)
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    // the menu's height for what is in it now (a menu does not change size while it is up)
    function menuFit() {
        const rows = [Privacy.casts.length, Privacy.microphones.length, Privacy.cameras.length, Windows.windows.filter(w => w.hidden).length].filter(n => n > 0)
        return Math.min(560, Theme.headH + 22 + rows.reduce((h, n) => h + 36 + n * (Theme.rowH + 6), 0))
    }

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        shown: Privacy.active
        onShownChanged: if (!shown) menu.open = false
        icon: "privacy-symbolic"
        tip: [Privacy.screen ? I18n.tr("Screen") : "", Privacy.microphone ? I18n.tr("Microphone") : "", Privacy.camera ? I18n.tr("Camera") : ""].filter(s => s).join(" · ")
        tipSub: part.names.join(", ")
        contextRows: Privacy.shares.map(c => ({ text: I18n.tr("Stop: %1").arg(Privacy.appName(c.app)), danger: true, run: () => Privacy.stop(c.id) }))
            .concat(Privacy.microphone ? [{ text: Audio.micMuted ? I18n.tr("Unmute the microphone") : I18n.tr("Mute the microphone"), run: () => Audio.toggleMicMute() }] : [])
            .concat([{ sep: true }, { text: I18n.tr("Indicator settings…"), run: () => Shell.openSettings("indicators") }])
        onClicked: { if (!menu.open) menu.menuHeight = part.menuFit(); menu.toggle() }
    }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: 440; menuHeight: 360; fit: true
        title: I18n.tr("Privacy")
        content: Component { Popup {} }
    }
}
