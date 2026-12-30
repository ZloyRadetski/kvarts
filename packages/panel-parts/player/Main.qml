import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The media player applet: the card on the panel; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.player." + key, fallback, bar ? bar.screen : null) }
    readonly property bool vertical: bar ? bar.vertical === true : false
    readonly property int slot: bar && bar.slot ? bar.slot : 46
    // sizes follow the data, not `visible`
    implicitWidth: vertical ? slot : player.implicitWidth
    implicitHeight: vertical ? (player.shown ? slot : 0) : slot

    // the cover, the track, the position, the buttons; and the list of players when there are several
    // (counted on opening: a menu does not change size while it is up)
    function menuFit() {
        const n = Media.players.length
        return Theme.headH + 22 + 446 + (n > 1 ? 40 + n * (Theme.rowH + 2) : 0)
    }

    Player {
        id: player
        anchors.centerIn: parent
        slot: part.slot - 8
        bar: part.bar
        vertical: part.vertical
        cardWidth: part.opt("width", 250)
        showCard: part.opt("show", true)
        onMenuRequested: { if (!menu.open) menu.menuHeight = part.menuFit(); menu.toggle() }
    }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("menu_width", 420)
        menuHeight: 320; fit: true
        title: I18n.tr("Player")
        content: Component { Popup { look: part.opt("cover", "grain") } }
    }
}
