import Quickshell
import QtQuick
import Kvarts 1.0

// What a taskbar icon shows on hover. An app that is not running: its name and what it does. A running
// one: its windows with their pictures — click to switch, ✕ or middle click to close.
//     TaskTip { id: tip; bar: win; room: barThickness }
//     onContainsMouseChanged: containsMouse ? tip.hover(iconItem, key) : tip.leave(key)
// The card stays while the pointer is on it and glides along when you move to the next icon.
PopupWindow {
    id: root
    required property var bar          // the panel window; needs `pos`
    property int room: bar.vertical ? bar.width : bar.height   // how far the panel reaches from its screen edge

    readonly property var screen: bar.screen
    property bool hints: true          // a hint for apps that are not running (the panel decides)
    property bool previews: true       // window pictures for apps that are running
    property int delay: 450            // ms before the card opens
    property int previewWidth: 200     // width of one picture

    // the pointer is on the panel (the panel says). An icon's own "left" can get lost: it moved from under the
    // pointer (magnification) or was rebuilt, so the card also goes when the pointer is on neither
    property bool pointerOnBar: true
    onPointerOnBarChanged: pointerChanged()

    property string key: ""
    property Item target: null
    property bool open: false
    property string hoveredKey: ""
    property Item hoveredItem: null

    function hover(item, k) {
        hoveredKey = k; hoveredItem = item
        closeT.stop()
        if (bar.menuOpen) return
        if (open) { show(); if (!pointerOnBar) closeT.restart() }
        else openT.restart()
    }
    function leave(k) {
        if (k !== hoveredKey) return
        hoveredKey = ""; openT.stop()
        if (open) closeT.restart()
    }
    // at once, without the delay (something is being dragged over the icon)
    function openFor(item, k) {
        hoveredKey = k; hoveredItem = item
        openT.stop(); closeT.stop()
        if (!bar.menuOpen) show()
    }
    function dismiss() { openT.stop(); closeT.stop(); open = false }
    function show() {
        const g = Windows.group(hoveredKey)
        if (!g || (g.windows.length > 0 && previews ? false : !hints)) { open = false; return }
        key = hoveredKey; target = hoveredItem
        place()
        open = true
    }
    Timer { id: openT; interval: root.delay; onTriggered: if (root.hoveredKey && root.pointerOnBar && !root.bar.menuOpen) root.show() }
    Timer { id: closeT; interval: 220; onTriggered: { if (!root.onCard && (!root.hoveredKey || !root.pointerOnBar)) root.open = false } }
    // focus moved to another window: the card goes, even if the panel never heard the pointer leave (not while
    // the pointer is on the card, whose tiles switch and close windows themselves)
    Connections { target: Windows; function onActiveChanged() { if (!root.onCard) root.dismiss() } }
    Connections { target: root.bar; function onMenuOpenChanged() { if (root.bar.menuOpen) root.dismiss() } }

    readonly property var group: key ? Windows.group(key) : undefined
    readonly property var entry: group ? Apps.entry(group.app) : null
    readonly property var windows: group ? group.windows : []
    readonly property bool showWindows: previews && windows.length > 0
    onGroupChanged: if (!group) dismiss()
    // the last window was closed from the card and there are no hints to fall back to
    onShowWindowsChanged: if (!showWindows && !hints) dismiss()

    // pictures: now, and again while the card is up
    readonly property string ids: showWindows ? windows.map(w => w.id).join(",") : ""
    function refresh() { if (open && ids) Windows.requestThumbnails(ids.split(",")) }
    onIdsChanged: refresh()
    onOpenChanged: { if (open) { visible = true; refresh() } }
    Timer { interval: 2500; repeat: true; running: root.open && root.ids !== ""; onTriggered: root.refresh() }

    // ---- geometry: the popup is a transparent strip along the panel; the card moves inside it
    readonly property bool vertical: bar.pos === "left" || bar.pos === "right"
    readonly property int gap: 8
    readonly property int tileW: previewWidth
    readonly property int tileH: Math.round(tileW * 0.62)
    readonly property real longest: (vertical ? screen.height : screen.width) - 2 * gap
    // many windows: smaller tiles rather than a card wider than the screen
    readonly property real fit: !showWindows ? 1
        : Math.min(1, vertical ? (longest - 12) / (windows.length * (tileH + 40))
                               : (longest - 12) / (windows.length * (tileW + 12)))
    anchor.window: bar
    anchor.rect: Qt.rect(bar.pos === "left" ? room : bar.pos === "right" ? bar.width - room : 0,
                         bar.pos === "top" ? room : bar.pos === "bottom" ? bar.height - room : 0,
                         vertical ? 1 : bar.width, vertical ? bar.height : 1)
    anchor.edges: bar.pos === "top" ? Edges.Bottom | Edges.Left : bar.pos === "left" ? Edges.Right | Edges.Top
                : bar.pos === "right" ? Edges.Left | Edges.Top : Edges.Top | Edges.Left
    anchor.gravity: bar.pos === "top" ? Edges.Bottom | Edges.Right : bar.pos === "left" ? Edges.Right | Edges.Bottom
                  : bar.pos === "right" ? Edges.Left | Edges.Bottom : Edges.Top | Edges.Right
    implicitWidth: vertical ? Math.max(tileW + 12, 300) + gap : bar.width
    implicitHeight: vertical ? bar.height : tileH + 52 + gap
    color: "transparent"
    mask: Region { item: root.open ? reach : null }

    // where the icon is along the panel; taken when shown, so the card does not follow magnification
    property real centre: 0
    function place() {
        if (!target) return
        const p = bar.contentItem.mapFromItem(target, target.width / 2, target.height / 2)
        centre = vertical ? p.y : p.x
    }

    Connections { target: fx; function onActiveChanged() { if (!fx.active) root.visible = false } }
    Fx { id: fx; target: card; shown: root.open; event: "tooltip"; edge: root.bar.pos }

    // the card plus the gap to the panel, so the pointer can travel from the icon to the card (input region)
    Item {
        id: reach
        x: card.x - (root.bar.pos === "left" ? root.gap : 0)
        y: card.y - (root.bar.pos === "top" ? root.gap : 0)
        width: card.width + (root.vertical ? root.gap : 0)
        height: card.height + (root.vertical ? 0 : root.gap)
        // only the gap: a HoverHandler on a sibling of the card loses the pointer to the card's tiles
        HoverHandler { id: gapHover }
    }
    // the card itself: an ancestor of its tiles, so it stays hovered while the pointer is over a tile
    property Item dragTile: null      // the window picture something is being dragged over
    readonly property bool onCard: cardHover.hovered || gapHover.hovered || cardDrag.containsDrag || dragTile !== null
    onOnCardChanged: pointerChanged()
    function pointerChanged() { if (onCard) closeT.stop(); else if (open) { if (pointerOnBar && hoveredKey) closeT.stop(); else closeT.restart() } }

    Surface {
        id: card
        material: "menu"
        // glide and resize only between two icons, not on first appearance
        property bool settled: false
        Connections { target: root; function onOpenChanged() { if (!root.open) card.settled = false; else Qt.callLater(() => card.settled = true) } }
        readonly property bool glide: settled && Anim.on
        width: content.item ? content.item.implicitWidth : 0
        height: content.item ? content.item.implicitHeight : 0
        x: root.vertical ? (root.bar.pos === "left" ? root.gap : root.width - width - root.gap)
                         : Math.round(Math.max(root.gap, Math.min(root.centre - width / 2, root.width - width - root.gap)))
        y: root.vertical ? Math.round(Math.max(root.gap, Math.min(root.centre - height / 2, root.height - height - root.gap)))
                         : (root.bar.pos === "top" ? root.gap : root.height - height - root.gap)
        Behavior on x { enabled: card.glide; NumberAnimation { duration: Anim.ms(180); easing.type: Easing.OutCubic } }
        Behavior on y { enabled: card.glide; NumberAnimation { duration: Anim.ms(180); easing.type: Easing.OutCubic } }
        Behavior on width { enabled: card.glide; NumberAnimation { duration: Anim.ms(180); easing.type: Easing.OutCubic } }
        Behavior on height { enabled: card.glide; NumberAnimation { duration: Anim.ms(180); easing.type: Easing.OutCubic } }
        clip: true
        HoverHandler { id: cardHover }
        DragHover { id: cardDrag; anchors.fill: parent; armed: false }

        Loader { id: content; active: root.visible; sourceComponent: root.showWindows ? windowsC : hintC }
    }

    Component { id: hintC
        Item {
            id: hint
            readonly property string name: root.entry ? root.entry.name : (root.group ? root.group.app : "")
            readonly property string about: root.entry ? (root.entry.comment || root.entry.genericName || "") : ""
            // as wide as the longer line, up to a limit; measured apart, because a wrapped Text's own
            // implicit width depends on the width we give it
            readonly property int textWidth: Math.min(250, Math.ceil(Math.max(nameSize.advanceWidth, about ? aboutSize.advanceWidth : 0)) + 2)
            implicitWidth: textWidth + 28
            implicitHeight: col.implicitHeight + 20
            TextMetrics { id: nameSize; font: title.font; text: hint.name }
            TextMetrics { id: aboutSize; font: sub.font; text: hint.about }
            Column {
                id: col
                x: 14; y: 10; width: hint.textWidth; spacing: 3
                Text { id: title; width: parent.width; text: hint.name; elide: Text.ElideRight
                       color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                Text { id: sub; width: parent.width; visible: text !== ""; text: hint.about
                       wrapMode: Text.WordWrap; maximumLineCount: 3; elide: Text.ElideRight
                       color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
            }
        }
    }

    Component { id: windowsC
        Item {
            implicitWidth: tiles.implicitWidth + 12
            implicitHeight: tiles.implicitHeight + 12
            Grid {
                id: tiles
                x: 6; y: 6
                rows: root.vertical ? 100 : 1
                columns: root.vertical ? 1 : 100
                Repeater {
                    // by count, so a title change does not rebuild the tiles
                    model: root.windows.length
                    delegate: Item {
                        id: tile
                        required property int index
                        readonly property var win: root.windows[index] || ({ id: "", title: "" })
                        readonly property bool current: win.id === Windows.active
                        implicitWidth: Math.floor((root.tileW + 12) * root.fit)
                        implicitHeight: Math.floor((root.tileH + 40) * root.fit)
                        Cut {
                            anchors.fill: parent; anchors.margins: 1
                            size: Theme.rTile
                            fill: (tile.current ? Style.row.on : area.containsMouse || closeArea.containsMouse ? Style.row.hover : Style.row).fill
                            Behavior on fill { ColorAnimation { duration: Anim.ms(100) } }
                        }
                        MouseArea {
                            id: area
                            anchors.fill: parent; hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                            onClicked: mouse => {
                                if (mouse.button === Qt.MiddleButton) { Windows.close(tile.win.id); return }
                                Windows.activate(tile.win.id); root.dismiss()
                            }
                        }
                        // drag something onto a picture: that window comes forward
                        DragHover {
                            anchors.fill: parent; z: 1
                            onContainsDragChanged: {
                                if (containsDrag) root.dragTile = tile
                                else if (root.dragTile === tile) root.dragTile = null
                            }
                            onTriggered: Windows.activate(tile.win.id)
                        }
                        AppIcon { id: icon; x: 6; y: 7; size: 16; app: root.group ? root.group.app : ""; icon: tile.win.icon || "" }
                        Text {
                            x: 28; anchors.verticalCenter: icon.verticalCenter
                            width: tile.width - x - (closeButton.visible ? 28 : 6)
                            text: tile.win.title || ""; elide: Text.ElideRight
                            color: tile.current ? Theme.inkBright : Theme.ink
                            font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                        }
                        Cut {
                            id: closeButton
                            visible: area.containsMouse || closeArea.containsMouse
                            x: tile.width - width - 5; anchors.verticalCenter: icon.verticalCenter
                            width: 20; height: 20; size: Theme.rTag
                            fill: closeArea.containsMouse ? Theme.red : "transparent"
                            Text { anchors.centerIn: parent; text: "✕"; font.pixelSize: Theme.fLabel
                                   color: closeArea.containsMouse ? Theme.inkBright : Theme.dim }
                            MouseArea { id: closeArea; anchors.fill: parent; hoverEnabled: true
                                        onClicked: Windows.close(tile.win.id) }
                        }
                        Rectangle {
                            id: frame
                            x: 6; y: 30; width: tile.width - 12; height: tile.height - 36
                            color: Theme.well
                            border.width: Theme.border; border.color: tile.current ? Theme.accent : Theme.line
                            Image {
                                id: shot
                                anchors.fill: parent; anchors.margins: 2
                                source: Windows.thumbnails[tile.win.id] || ""
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true; cache: false; retainWhileLoading: true
                                sourceSize: Qt.size(width * 2, height * 2)
                                smooth: true; mipmap: true
                                opacity: status === Image.Ready || status === Image.Loading && implicitWidth > 0 ? 1 : 0
                                Behavior on opacity { NumberAnimation { duration: Anim.ms(150) } }
                            }
                            // until the picture arrives (or if there is none)
                            AppIcon { anchors.centerIn: parent; visible: shot.opacity === 0
                                      size: Math.min(40, frame.height - 12); app: root.group ? root.group.app : ""; icon: tile.win.icon || "" }
                            Icon { visible: !!tile.win.hidden; x: frame.width - width - 6; y: 6; size: 16; name: "view-hidden-symbolic"; color: Theme.dim }
                        }
                    }
                }
            }
        }
    }
}
