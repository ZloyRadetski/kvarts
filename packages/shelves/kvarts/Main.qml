import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The built-in shelf. Several things lie in a pile that is dragged as a whole; a click unfolds it into a grid, where
// one thing, or the chosen ones, are taken. The bar at the top moves the card; pushed against the left or right edge
// of the screen it folds into a tab, which opens on a click or when something is dragged over it.
// Called by its shortcut it takes the keyboard: arrows, Space, Enter, Ctrl+C, Delete, Esc.
// What is on the shelf and where it stands is kept by `Shelf`; this file only decides the look.
PanelWindow {
    id: win
    readonly property var v: Shelf.view
    readonly property var items: Shelf.items
    readonly property bool folded: v.folded && !hold
    // something is dragged over the tab: the card stands open for it. It lasts a moment longer than the drag is over
    // the shelf, since the drag leaves the tab before it reaches the card that takes its place
    property bool hold: false
    readonly property bool dragOver: drop.containsDrag || tabDrop.containsDrag
    onDragOverChanged: if (dragOver) { letGo.stop(); hold = true } else letGo.restart()
    Timer { id: letGo; interval: 700; onTriggered: win.hold = false }
    // while the user resizes it, and until the settings have it: 0 = as set
    property int liveTile: 0
    property int liveWidth: 0
    readonly property int setTile: Config.get("shelves.kvarts.tile", 76)
    readonly property int setWidth: Config.get("shelves.kvarts.width", 264)
    onSetTileChanged: liveTile = 0
    onSetWidthChanged: liveWidth = 0
    readonly property int tile: liveTile || setTile
    property bool unfolded: false                   // the grid instead of the pile
    readonly property bool grid: items.length > 1 && (unfolded || Config.get("shelves.kvarts.unfold", false))
    property var chosen: []                         // ids chosen in the grid
    property string trouble: ""
    // the thing the arrows are on, in the grid
    property int cursor: 0
    readonly property bool keyed: v.keys === true && v.open && !folded
    // taken off can be taken back: the message stands in the card
    function takeOff(ids) { Shelf.remove(ids, true); notice.say(I18n.tr("Removed"), I18n.tr("Undo")); late.restart() }
    // what a key acts on: the chosen ones, else the one under the arrows, else the whole pile
    function aimed() {
        const list = chosen.length ? items.filter(i => chosen.includes(i.id)) : grid ? items.slice(cursor, cursor + 1) : items
        return list.map(i => i.id)
    }
    function step(by) {
        if (!items.length) return
        if (!grid) { unfolded = items.length > 1; return }
        cursor = Math.max(0, Math.min(items.length - 1, cursor + by))
        cells.positionViewAtIndex(cursor, GridView.Contain)
    }
    function key(e) {
        const ctrl = e.modifiers & Qt.ControlModifier, ids = aimed()
        if (e.key === Qt.Key_Escape) Shelf.show(false)
        else if (ctrl && e.key === Qt.Key_Z && notice.open) { notice.dismiss(); Shelf.undo() }
        else if (ctrl && e.key === Qt.Key_C && ids.length) Shelf.act(ids, "copy")
        else if (e.key === Qt.Key_Delete && ids.length) takeOff(ids)
        else if (e.key === Qt.Key_Left) step(-1)
        else if (e.key === Qt.Key_Right) step(1)
        else if (e.key === Qt.Key_Up) step(-cells.columns)
        else if (e.key === Qt.Key_Down) step(cells.columns)
        else if (e.key === Qt.Key_Space && grid && items[cursor]) {
            const id = items[cursor].id
            chosen = chosen.includes(id) ? chosen.filter(i => i !== id) : chosen.concat(id)
        } else if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && ids.length) {
            if (items.length > 1 && !grid) unfolded = true
            else Shelf.act(ids, "open")
        } else return
        e.accepted = true
    }
    // exclusive for a moment so that the keys arrive here, then like any window: a click elsewhere takes them away
    Timer { id: grabbing; interval: 200 }
    onKeyedChanged: if (keyed) { cursor = 0; grabbing.restart(); card.forceActiveFocus() }

    // ---- where it stands ----
    property real px: 0
    property real py: 0
    property string output: ""
    screen: Quickshell.screens.find(s => s.name === output) ?? Quickshell.screens[0]
    readonly property bool leftSide: px + card.width / 2 < screen.width / 2

    // The window is the whole screen and stands still, the card moves in it: a window that follows the pointer moves
    // with a delay, and the pointer, counted from its corner, runs back and forth. Beside the card clicks go through.
    anchors { top: true; left: true; right: true; bottom: true }
    exclusionMode: ExclusionMode.Ignore             // its place is counted from the corner of the screen
    mask: Region { item: card }
    color: "transparent"
    // KWin makes the window type from this name, and by it leaves the shelf out of screen shares
    WlrLayershell.namespace: "utility"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: !keyed ? WlrKeyboardFocus.None : grabbing.running ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand
    visible: (v.open || fx.active) && !folded

    onVChanged: Qt.callLater(settle)     // it answers with a new view itself
    Component.onCompleted: settle()
    function settle() {
        if (!v.open) { unfolded = false; chosen = []; trouble = ""; notice.dismiss(); return }
        const at = v.output || Windows.pointerOutput
        const s = Quickshell.screens.find(o => o.name === at) ?? Quickshell.screens[0]
        output = s.name
        if (v.near || !v.output) {
            const side = Config.get("shelf.place", "pointer")
            if (v.near && side === "pointer") {
                px = v.x - card.width / 2
                py = v.y + 28 + card.height > s.height ? v.y - 28 - card.height : v.y + 28
            } else {
                px = side === "left" ? 12 : s.width - card.width - 12
                py = (s.height - card.height) / 2
            }
            px = Math.max(8, Math.min(s.width - card.width - 8, px))
            py = Math.max(8, Math.min(s.height - card.height - 8, py))
            keep(false)
        } else if (!mover.pressed && !drag.active) {
            px = Math.max(0, Math.min(s.width - card.width, v.x))
            py = Math.max(0, Math.min(s.height - 72, v.y))
        }
    }
    // where a drop is taken: a window under the shelf that draws its drag itself gives it over to the system there
    Binding {
        target: Shelf; property: "area"
        value: !win.v.open ? null
            : win.folded ? { output: win.output, x: tab.margins.left, y: tab.margins.top, w: tab.implicitWidth, h: tab.implicitHeight }
            : { output: win.output, x: card.x, y: card.y, w: card.width, h: card.height }
    }
    function keep(fold) { Shelf.place({ open: true, folded: fold, x: px, y: py, output }) }

    // called and then not used: it goes by itself
    Timer {
        interval: 6000
        running: win.v.open && win.items.length === 0 && !drop.containsDrag && !over.hovered && !notice.open && !win.keyed
        onTriggered: Shelf.show(false)
    }
    Connections { target: Shelf; function onRefused(why) { win.trouble = why; forget.restart() } }
    Timer { id: forget; interval: 5000; onTriggered: win.trouble = "" }
    onItemsChanged: {
        chosen = chosen.filter(id => items.some(i => i.id === id))
        if (items.length < 2) unfolded = false
        cursor = Math.max(0, Math.min(items.length - 1, cursor))
    }

    function titleOf(list) {
        return list.length === 1 ? list[0].name : I18n.tr("Things: {n}", { n: list.length })
    }
    function rowsFor(list) {
        const ids = list.map(i => i.id), one = list.length === 1 ? list[0] : null
        const there = list.filter(i => !i.missing), files = there.filter(i => i.path)
        const pinned = list.every(i => i.pinned)
        const rows = []
        if (there.some(i => i.kind !== "text")) rows.push({ text: I18n.tr("Open"), run: () => Shelf.act(ids, "open") })
        if (list.some(i => i.kind === "file")) rows.push({ text: I18n.tr("Show in the folder"), run: () => Shelf.act(list.filter(i => i.kind === "file").map(i => i.id), "reveal") })
        if (one && !one.missing && one.kind === "image") {
            rows.push({ text: I18n.tr("Edit"), run: () => Shelf.act(ids, "edit") })
            rows.push({ text: I18n.tr("Save to a file"), run: () => Shelf.act(ids, "save") })
        }
        if (there.length) rows.push({ text: I18n.tr("Copy"), run: () => Shelf.act(there.map(i => i.id), "copy") })
        if (files.length) rows.push({ text: I18n.tr("Pack into an archive"), run: () => Shelf.act(files.map(i => i.id), "archive") })
        rows.push({ sep: true })
        rows.push({ text: pinned ? I18n.tr("Unpin") : I18n.tr("Pin"), run: () => Shelf.pin(ids, !pinned) })
        rows.push({ text: I18n.tr("Take off the shelf"), run: () => win.takeOff(ids) })
        return rows
    }
    function menuFor(item, list) {
        menu.open = false
        menu.item = item
        menu.rows = rowsFor(list)
        const y = item.mapToItem(null, 0, 0).y
        const need = menu.rows.length * Theme.itemH + 24
        menu.bar = { pos: y + item.height + need < screen.height ? "top" : "bottom", screen: { height: need + 140 } }
        menu.toggle()
    }
    ContextMenu { id: menu; menuWidth: 220 }

    Fx { id: fx; target: card; shown: win.v.open; event: "menu"; edge: "none" }

    DropArea {
        id: drop
        anchors.fill: card
        // what is pulled out of it must not fall back in and count as taken
        enabled: !card.pulling
        onEntered: drag => { if (Shelf.takes(drag)) drag.accept(Qt.CopyAction); else drag.accepted = false }
        onDropped: d => win.take(d)
    }
    function take(d) {
        if (!Shelf.addDrop(d)) { d.accepted = false; return }
        d.accept(Qt.CopyAction)
        if (v.folded) keep(true)
    }

    // ---- folded: a tab at the edge, a small window of its own ----
    PanelWindow {
        id: tab
        screen: win.screen
        anchors { top: true; left: true }
        margins.left: win.leftSide ? 0 : screen.width - implicitWidth
        margins.top: Math.round(Math.max(0, Math.min(screen.height - implicitHeight, win.py)))
        implicitWidth: 30
        implicitHeight: 72
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "utility"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        visible: win.v.open && win.folded
        DropArea {
            id: tabDrop
            anchors.fill: parent
            onEntered: drag => { if (Shelf.takes(drag)) drag.accept(Qt.CopyAction); else drag.accepted = false }
            onDropped: d => win.take(d)
        }
        Surface {
            material: "panel"
            anchors.fill: parent
            Column {
                anchors.centerIn: parent; spacing: 6
                Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "kvarts-shelf"; size: 18 }
                Text { anchors.horizontalCenter: parent.horizontalCenter; visible: win.items.length > 0; text: win.items.length; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
            }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.keep(false) }
        }
    }

    component Glyph: Surface {
        id: g
        property string icon: ""
        property string name: ""
        signal clicked()
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: name
        Accessible.onPressAction: clicked()
        Keys.onSpacePressed: clicked()
        Keys.onReturnPressed: clicked()
        Corners { shown: g.activeFocus; gap: 0 }
        width: 24; height: 24; radius: Theme.rTag; border.width: 0
        color: gm.pressed ? Style.quiet.press.fill : gm.containsMouse ? Style.quiet.hover.fill : Style.quiet.fill
        Glide { on: gm.containsMouse }
        Icon { anchors.centerIn: parent; name: g.icon; size: 14; color: gm.containsMouse ? Theme.inkBright : Theme.dim }
        Press { down: gm.pressed; amount: 0.88 }
        MouseArea { id: gm; anchors.fill: parent; hoverEnabled: true; onClicked: g.clicked() }
    }

    // the picture of one thing: its thumbnail, a piece of the text, or the icon of its kind
    component Look: Surface {
        id: look
        property var it: ({})
        property color behind: Theme.paper      // what its corners are cut into
        color: Theme.well; radius: Theme.rTile
        Image {
            id: photo
            anchors.fill: parent
            visible: !!look.it.thumb && !look.it.missing
            source: win.visible && visible ? FilePick.url(look.it.thumb) : ""
            fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true; cache: false
            sourceSize: Qt.size(256, 256)
        }
        Cut { visible: photo.visible; anchors.fill: parent; hole: true; size: look.radius; fill: look.behind; line: Theme.plate }
        Text {
            anchors.fill: parent; anchors.margins: 6; anchors.rightMargin: 4
            visible: look.it.kind === "text"
            text: look.it.text || ""; color: Theme.ink; wrapMode: Text.Wrap; elide: Text.ElideRight
            textFormat: Text.PlainText
            font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
        Image {
            readonly property string named: look.it.icon || "text-x-generic"
            readonly property string themed: Icons.path(named)
            anchors.centerIn: parent
            visible: !look.it.thumb && look.it.kind !== "text" && !look.it.missing
            width: Math.min(48, look.width * 0.6); height: width
            sourceSize: Qt.size(64, 64)
            source: !(win.visible && visible) ? "" : themed ? FilePick.url(themed) : Quickshell.iconPath(named, true)
        }
        Icon { anchors.centerIn: parent; visible: look.it.missing === true; name: "dialog-warning-symbolic"; size: 22; color: Theme.redBright }
        Surface {
            anchors { right: parent.right; top: parent.top; margins: 6 }
            visible: look.it.pinned === true
            width: 18; height: 18; radius: Theme.rTag; color: Theme.button; border.color: Theme.plate
            Icon { anchors.centerIn: parent; name: "pin"; size: 11; color: Theme.inkBright }
        }
    }

    function settled() {
        const out = px < -20 || px + card.width > screen.width + 20
        px = Math.max(0, Math.min(screen.width - card.width, px))
        keep(out)
    }

    // the user's own bindings for windows: wider and narrower, and in height the pictures grow
    WindowDrag {
        id: drag
        target: card
        output: win.output
        property rect was
        property int wasTile
        onStarted: { was = Qt.rect(card.x, card.y, card.width, card.height); wasTile = win.tile }
        onMoved: (dx, dy) => {
            win.px = Math.max(-from.x + was.x, Math.min(win.screen.width - from.x + was.x, was.x + dx))
            win.py = Math.max(0, Math.min(win.screen.height - card.height, was.y + dy))
        }
        onResized: (dx, dy, left, top) => {
            const room = left ? was.x + was.width : win.screen.width - was.x
            win.liveWidth = Math.round(Math.max(200, Math.min(480, room, was.width + (left ? -dx : dx))))      // as in settings.toml
            if (win.items.length) {
                const rows = win.grid ? Math.max(1, Math.min(4, Math.ceil(win.items.length / cells.columns))) : 1
                win.liveTile = Math.round(Math.max(56, Math.min(140, wasTile + (top ? -dy : dy) / rows)))
            }
            win.px = left ? was.x + was.width - card.width : was.x
            win.py = top ? was.y + was.height - card.height : was.y
        }
        onFinished: (resizing, x, y, output) => {
            const there = Quickshell.screens.find(s => s.name === output)
            if (resizing) {
                if (win.liveWidth && win.liveWidth !== win.setWidth) Config.set("shelves.kvarts.width", win.liveWidth)
                if (win.liveTile && win.liveTile !== win.setTile) Config.set("shelves.kvarts.tile", win.liveTile)
                win.py = Math.max(0, Math.min(win.screen.height - card.height, win.py))
                win.keep(false)
            } else if (there && output !== win.output) {        // let go on another screen
                win.px = Math.max(0, Math.min(there.width - card.width, x - from.x + was.x))
                win.py = Math.max(0, Math.min(there.height - card.height, y - from.y + was.y))
                win.output = output
                win.keep(false)
            } else win.settled()
        }
        onClosing: Shelf.show(false)
    }

    // ---- open: the card ----
    Surface {
        material: "menu"
        id: card
        property bool pulling: false
        x: Math.round(win.px)
        y: Math.round(Math.max(0, Math.min(win.screen.height - height, win.py)))
        width: win.liveWidth || win.setWidth
        height: head.height + body.height + (win.trouble ? 30 : 0) + (notice.visible ? notice.height + 8 : 0) + (win.keyed ? hints.height + 8 : 0) + 10
        Keys.onPressed: e => win.key(e)
        border.color: drop.containsDrag ? Theme.inkBright : Theme.line
        HoverHandler { id: over }
        Corners { shown: drop.containsDrag }

        Item {
            id: head
            width: parent.width; height: 32
            MouseArea {
                id: mover
                anchors.fill: parent
                property point from
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                onPressed: m => from = Qt.point(m.x, m.y)
                onPositionChanged: m => {
                    if (!pressed) return
                    win.px = Math.max(-from.x, Math.min(win.screen.width - from.x, win.px + m.x - from.x))
                    win.py = Math.max(0, Math.min(win.screen.height - card.height, win.py + m.y - from.y))
                }
                // pushed over an edge: out of the way
                onReleased: win.settled()
            }
            Text {
                anchors { left: parent.left; leftMargin: 12; right: tools.left; verticalCenter: parent.verticalCenter }
                elide: Text.ElideRight
                text: win.chosen.length ? I18n.tr("Chosen: {n}", { n: win.chosen.length }) : win.items.length > 1 ? I18n.tr("Shelf") + "  " + win.items.length : I18n.tr("Shelf")
                color: win.chosen.length ? Theme.inkBright : Theme.dim
                font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.weight: Font.Medium; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
            }
            Row {
                id: tools
                anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                Glyph {
                    visible: win.items.length > 1 && !Config.get("shelves.kvarts.unfold", false)
                    icon: win.grid ? "kvarts-pile" : "view-grid"
                    name: win.grid ? I18n.tr("Show as a pile") : I18n.tr("Show everything")
                    onClicked: { win.unfolded = !win.unfolded; win.chosen = [] }
                }
                Glyph {
                    id: more
                    visible: win.items.length > 0
                    icon: "view-more"
                    name: I18n.tr("More")
                    onClicked: win.menuFor(more, win.items)
                }
                Glyph { icon: "window-close-symbolic"; name: I18n.tr("Close"); onClicked: Shelf.show(false) }
            }
        }

        Item {
            id: body
            y: head.height
            width: parent.width
            height: win.items.length === 0 ? 96 : win.grid ? Math.min(cells.contentHeight, (win.tile + 28) * 4) : win.tile + 58

            // nothing yet
            Column {
                visible: win.items.length === 0
                anchors.centerIn: parent; spacing: 8
                Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "kvarts-shelf"; size: 26; color: drop.containsDrag ? Theme.inkBright : Theme.dim }
                Text { text: I18n.tr("Drop it here"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
            }

            // one thing, or a pile
            Item {
                visible: win.items.length > 0 && !win.grid
                anchors.fill: parent
                Repeater {
                    model: win.grid ? [] : win.items.slice(0, 3).reverse()
                    delegate: Look {
                        required property var modelData
                        required property int index
                        readonly property int depth: Math.min(3, win.items.length) - 1 - index
                        it: modelData
                        width: win.tile + 14; height: width
                        x: (body.width - width) / 2; y: 6
                        rotation: depth === 0 ? 0 : depth === 1 ? -6 : 7
                        antialiasing: true
                    }
                }
                Text {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 12; rightMargin: 12; bottomMargin: 10 }
                    horizontalAlignment: Text.AlignHCenter; elide: Text.ElideMiddle
                    textFormat: Text.PlainText
                    text: win.items.length ? win.titleOf(win.items) : ""
                    color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                }
                Pull {
                    id: pile
                    list: win.items
                    Accessible.role: Accessible.Button
                    Accessible.name: win.items.length ? win.titleOf(win.items) : ""
                    Accessible.onPressAction: if (win.items.length > 1) win.unfolded = true; else Shelf.act([win.items[0].id], "open")
                    Corners { shown: win.keyed; gap: -4 }
                    onClicked: m => {
                        if (m.button === Qt.RightButton) win.menuFor(pile, win.items)
                        else if (win.items.length > 1) win.unfolded = true
                    }
                    onDoubleClicked: if (win.items.length === 1) Shelf.act([win.items[0].id], "open")
                }
            }

            // all of them
            GridView {
                id: cells
                visible: win.grid
                anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                clip: true; boundsBehavior: Flickable.StopAtBounds
                readonly property int columns: Math.max(1, Math.floor(width / (win.tile + 8)))
                cellWidth: Math.floor(width / columns); cellHeight: win.tile + 28
                readonly property var chosenItems: win.chosen.length ? win.items.filter(i => win.chosen.includes(i.id)) : []
                model: win.visible && win.grid ? win.items : []
                delegate: Item {
                    id: cell
                    required property var modelData
                    required property int index
                    Accessible.role: Accessible.ListItem
                    Accessible.name: modelData.name
                    Accessible.selected: on
                    Accessible.onPressAction: Shelf.act([modelData.id], "open")
                    readonly property bool on: win.chosen.includes(modelData.id)
                    width: cells.cellWidth; height: cells.cellHeight
                    Cut { anchors.fill: parent; anchors.margins: 1; size: Theme.radius * Style.tile.radius; fill: cell.on ? Style.tile.on.fill : "transparent"; lineWidth: Style.tile.on.line_width; line: cell.on ? Style.tile.on.line : "transparent" }
                    Corners { shown: win.keyed && win.cursor === cell.index; gap: -2 }
                    Look { it: cell.modelData; behind: cell.on ? Style.tile.on.fill : Theme.paper; anchors.horizontalCenter: parent.horizontalCenter; y: 6; width: win.tile - 4; height: win.tile - 8 }
                    Text {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 5 }
                        horizontalAlignment: Text.AlignHCenter; elide: Text.ElideMiddle; textFormat: Text.PlainText
                        text: cell.modelData.name; color: cell.modelData.missing ? Theme.dim : Theme.ink
                        font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.strikeout: cell.modelData.missing
                    }
                    Pull {
                        id: hold
                        // the chosen ones go together; one that is not among them goes alone
                        list: cell.on ? cells.chosenItems : [cell.modelData]
                        onClicked: m => {
                            if (m.button === Qt.RightButton) { win.menuFor(cell, list); return }
                            win.chosen = cell.on ? win.chosen.filter(i => i !== cell.modelData.id) : win.chosen.concat(cell.modelData.id)
                        }
                        onDoubleClicked: Shelf.act([cell.modelData.id], "open")
                    }
                }
            }
        }
        Text {
            id: hints
            visible: win.keyed
            anchors { left: parent.left; right: parent.right; leftMargin: 10; rightMargin: 10; top: body.bottom }
            text: I18n.tr("Enter open · Space choose · Delete take off · Esc close")
            wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
            color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
        }
        Notice {
            id: notice
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: win.trouble ? 36 : 8 }
            onActed: { Shelf.undo(); if (win.keyed) card.forceActiveFocus() }
            // the service keeps it no longer than this
            Timer { id: late; interval: 30000; onTriggered: notice.dismiss() }
        }
        Text {
            visible: win.trouble !== ""
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 10 }
            text: win.trouble; elide: Text.ElideRight; color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
    }

    // takes the things of `list` out to another program
    component Pull: FileArea {
        property var list: []
        readonly property var live: list.filter(i => !i.missing)
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        paths: live.filter(i => i.path).map(i => i.path)
        text: live.filter(i => !i.path).map(i => i.text).join("\n")
        name: live.length === 1 ? live[0].name : ""
        picture: live.length ? live[0].thumb : ""
        icon: live.length ? live[0].icon : ""
        property var going: []
        onDraggingChanged: { if (dragging) going = live.map(i => i.id); card.pulling = dragging }
        onTaken: Shelf.taken(going)
    }
}
