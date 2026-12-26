import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The system tray. Icons over the limit, and those named as hidden, show up when the arrow is clicked;
// an icon that asks for attention is always there, unless it is never to be shown.
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.tray." + key, fallback) }
    readonly property bool vertical: bar ? bar.vertical === true : false
    readonly property int slot: bar && bar.slot ? bar.slot : 40
    readonly property int cell: 30
    property bool expanded: false

    readonly property var all: Tray.items.values.filter(i => Tray.place(i) !== "gone")
    readonly property int limit: opt("max", 8)
    readonly property var normal: {
        const ok = all.filter(i => Tray.place(i) !== "arrow")
        const first = limit > 0 ? ok.slice(0, limit) : ok
        return all.filter(i => first.includes(i) || Tray.needsAttention(i))
    }
    readonly property bool more: normal.length < all.length
    readonly property var shownItems: expanded ? all : normal
    onMoreChanged: if (!more) expanded = false

    // sizes follow the data: a positioner leaves invisible children out
    readonly property int length: shownItems.length * cell + (more ? 24 : 0)
    implicitWidth: vertical ? slot : length
    implicitHeight: vertical ? length : slot

    Grid {
        anchors.centerIn: parent
        flow: part.vertical ? Grid.TopToBottom : Grid.LeftToRight
        rows: part.vertical ? 1000 : 1
        columns: part.vertical ? 1 : 1000
        AppletButton {
            visible: part.more
            width: part.vertical ? part.slot : 24; height: part.vertical ? 24 : part.slot
            bar: part.bar
            shown: part.more
            icon: part.vertical ? (part.expanded ? "pan-down-symbolic" : "pan-up-symbolic") : (part.expanded ? "pan-end-symbolic" : "pan-start-symbolic")
            tip: part.expanded ? I18n.tr("Hide") : I18n.tr("Hidden icons: {n}", { n: part.all.length - part.normal.length })
            onClicked: part.expanded = !part.expanded
        }
        Repeater {
            model: Tray.items
            delegate: Item {
                required property var modelData
                visible: part.shownItems.includes(modelData)
                width: part.vertical ? part.slot : part.cell
                height: part.vertical ? part.cell : part.slot
                TrayItem { item: parent.modelData; window: part.bar; anchors.centerIn: parent; scale: part.slot < 34 ? 0.85 : 1 }
            }
        }
    }
}
