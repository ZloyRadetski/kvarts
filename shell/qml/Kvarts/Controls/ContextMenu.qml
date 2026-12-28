import Quickshell
import QtQuick
import Kvarts 1.0
import "menukeys.js" as MenuKeys

// The right-click menu of a thing on a panel. Either our own rows or an application's menu (`handle`, a tray item's).
//     ContextMenu { id: menu; item: button; bar: part.bar; rows: [{ text: "Mute", run: () => Audio.toggleMute() },
//                   { sep: true }, { text: "Speakers", current: true, run: … }] }
//     menu.toggle()
// Keys, those of PopupMenu: Up, Down, Home, End, Right to unfold, Left to fold, Enter or Space, Esc.
// Also { note: "…", strong: bool }: words that are only read (a question). `stay: true` on a row keeps the menu open after
// its `run` (which gives new rows), `focus: true` gives a row the keyboard when it appears: the safe answer of a question.
// A row with `rows` of its own unfolds them under itself: { text: "Output", value: "Speakers", rows: [ … ] }; one at a time.
// Its window is as tall as a menu may get and never changes size: rows may come and go while it is up (a submenu, a list
// that depends on what was just clicked), and a window resized while it is on the screen is stretched by the compositor.
// The card moves inside the window, and the pointer reaches only the card.
PopupWindow {
    id: root
    property Item item: null             // the menu opens beside it
    property var bar: null               // the panel's `bar`: `pos` = which screen edge it is on
    property var rows: []                // { text, run, current, danger, stay, focus }, { text, value, rows }, { note } or { sep: true }
    property var handle: null            // dbusmenu handle, used instead of `rows`
    property int menuWidth: 260

    // what is drawn: follows `rows` while the menu is open, stands still while it closes
    property var shownRows: []
    onRowsChanged: if (open) shownRows = rows

    property string unfolded: ""         // the text of the row whose own rows are shown

    property bool open: false
    property double closedAt: 0
    // a click on the icon first takes the grab away (the menu closes) and then arrives: it must not reopen it
    function toggle() { if (open) open = false; else if (Date.now() - closedAt > 200) open = true }
    onOpenChanged: {
        if (open) {
            unfolded = ""
            shownRows = rows
            pane.forceActiveFocus()     // no row is left with the focus of the last time
            locate()
            Popups.take(root)
            if (visible) {
                visible = false
                fx.reset()
                Qt.callLater(() => { if (root.open) root.visible = true })
            } else {
                visible = true
            }
        } else {
            closedAt = Date.now()
        }
    }
    // the rows that can take the keyboard, top to bottom; a tray program's own menu included
    function menuRows() {
        const out = []
        const walk = i => {
            if (!i.visible) return
            if (i.isMenuRow) { if (i.enabled) out.push(i); return }
            for (const c of i.children) walk(c)
        }
        walk(col)
        return out
    }
    function focusRow(r) {
        if (!r) return
        r.forceActiveFocus(Qt.TabFocusReason)
        const y = r.mapToItem(col, 0, 0).y
        flick.contentY = fade.reveal(y, r.height)
    }
    // up | down | left | right | home | end; true = used
    function key(name) {
        const list = menuRows()
        const at = list.findIndex(r => r.activeFocus)
        const cur = at < 0 ? null : list[at]
        const to = (from, delta) => focusRow(list[MenuKeys.step(list.length, from, delta, () => true)])
        if (name === "up") to(at, -1)
        else if (name === "down") to(at, 1)
        else if (name === "home") to(-1, 1)
        else if (name === "end") to(-1, -1)
        else if (name === "right") { if (cur && cur.branch === 1) cur.clicked() }
        else if (name === "left") {
            if (cur && cur.branch === 2) cur.clicked()
            else if (cur && cur.indent > 0) {
                const up = list.slice(0, at).reverse().find(r => r.branch === 2 && r.indent < cur.indent)
                if (up) { focusRow(up); up.clicked() }
            }
        } else return false
        return true
    }

    onVisibleChanged: {
        if (!visible) open = false
        // an autohiding panel stays out while its menu is up
        if (bar && bar.menuOpen !== undefined) bar.menuOpen = visible
    }
    Connections { target: Windows; function onActiveChanged() { root.open = false } }

    readonly property string pos: bar && bar.pos ? bar.pos : "bottom"
    readonly property int edge: pos === "top" ? Edges.Bottom : pos === "left" ? Edges.Right : pos === "right" ? Edges.Left : Edges.Top
    visible: false
    anchor.item: item
    anchor.edges: edge
    anchor.gravity: edge
    anchor.margins.top: side && bar ? -itemAt : -8
    anchor.margins.bottom: side && bar ? -(bar.height - itemAt - (item ? item.height : 0)) : -8
    anchor.margins.left: -8; anchor.margins.right: -8
    readonly property int tallest: (bar && bar.screen ? bar.screen.height : 900) - 140
    readonly property int fullHeight: Math.min(Math.max(1, col.implicitHeight) + 8, tallest)
    // rows that come or go while the menu is up: the card grows or shrinks smoothly (a tray menu unfolds by itself)
    property real cardHeight: fullHeight
    Behavior on cardHeight { enabled: Anim.on && root.open && !root.handle && fx.p > 0.999; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    // beside a vertical panel: where the item is along it, so the window can be centred on the panel and the card on the item
    property int itemAt: 0
    readonly property bool side: (pos === "left" || pos === "right")
    function locate() { if (side && item) itemAt = item.mapToItem(null, 0, 0).y }
    implicitWidth: menuWidth
    implicitHeight: tallest
    mask: Region { item: pane }
    color: "transparent"
    grabFocus: true

    Connections { target: fx; function onActiveChanged() { if (!fx.active && !root.open) root.visible = false } }
    Fx { id: fx; target: pane; shown: root.open; event: "menu"; edge: root.pos }
    Surface {
        id: pane
        material: "menu"
        readonly property real shownH: fx.stagger ? Math.max(Theme.itemH + 8, Math.round(root.cardHeight * fx.revealFrac)) : root.cardHeight
        readonly property real baseY: root.pos === "top" ? 0
           : !root.side ? parent.height - root.cardHeight
           : Math.max(0, Math.min(parent.height - root.cardHeight, root.itemAt + (root.item ? root.item.height : 0) / 2 - (root.bar.height - parent.height) / 2 - root.cardHeight / 2))
        width: parent.width; height: shownH
        y: (fx.stagger && fx.reverseStagger) ? (baseY + root.cardHeight - shownH) : baseY
        clip: true
        focus: true
        Keys.onEscapePressed: root.open = false
        Keys.onPressed: e => {
            const name = MenuKeys.name(e.key)
            if (name && name !== "escape" && root.key(name)) e.accepted = true
        }
        Flickable {     // a menu taller than the screen scrolls
            id: flick
            anchors { fill: parent; margins: 4 }
            contentWidth: width; contentHeight: col.implicitHeight
            contentY: (fx.stagger && fx.reverseStagger && fx.p < 0.999)
                      ? Math.max(0, col.implicitHeight - height) : 0
            clip: true; boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            width: parent.width
            Repeater {
                model: root.handle ? [] : root.shownRows
                delegate: Item {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool unfolds: !!modelData.rows
                    readonly property bool opened: unfolds && root.unfolded === modelData.text
                    width: col.width
                    height: modelData.sep ? 9 : modelData.note ? words.implicitHeight + 12 : Theme.itemH + (opened ? inner.implicitHeight : 0)
                    opacity: fx.stagger ? fx.itemOpacity(fx.p, index, root.shownRows.length, -1) : 1
                    scale: fx.stagger ? fx.itemScale(fx.p, index, root.shownRows.length, -1) : 1
                    transformOrigin: Item.Center
                    Rectangle { visible: !!row.modelData.sep; anchors.centerIn: parent; width: parent.width - 8; height: 1; color: Theme.line }
                    Text {
                        id: words
                        visible: !!row.modelData.note
                        x: 10; y: 6; width: parent.width - 20; wrapMode: Text.Wrap
                        text: row.modelData.note || ""; textFormat: Text.PlainText
                        color: row.modelData.strong ? Theme.inkBright : Theme.dim
                        font.family: Theme.fontUi; font.pixelSize: row.modelData.strong ? Theme.fBody : Theme.fNote
                        font.weight: row.modelData.strong ? Font.DemiBold : Font.Normal
                    }
                    MenuRow {
                        id: menuItem
                        visible: !row.modelData.sep && !row.modelData.note
                        branch: !row.unfolds ? 0 : row.opened ? 2 : 1
                        Component.onCompleted: if (row.modelData.focus) Qt.callLater(() => { if (menuItem) root.focusRow(menuItem) })
                        trail: row.unfolds ? (row.modelData.value ? row.modelData.value + "  " : "") + (row.opened ? "−" : "+") : ""
                        text: row.modelData.text || ""; danger: !!row.modelData.danger; current: !!row.modelData.current
                        onClicked: {
                            if (row.unfolds) root.unfolded = row.opened ? "" : row.modelData.text
                            else { if (!row.modelData.stay) root.open = false; row.modelData.run() }
                        }
                    }
                    Column {
                        id: inner
                        y: Theme.itemH
                        width: parent.width
                        visible: row.opened
                        Repeater {
                            model: row.opened ? row.modelData.rows : []
                            delegate: Item {
                                id: sub
                                required property var modelData
                                width: inner.width
                                height: modelData.sep ? 9 : Theme.itemH
                                Rectangle { visible: !!sub.modelData.sep; anchors.centerIn: parent; width: parent.width - 32; height: 1; color: Theme.line }
                                MenuRow {
                                    visible: !sub.modelData.sep
                                    indent: 12
                                    text: sub.modelData.text || ""; danger: !!sub.modelData.danger; current: !!sub.modelData.current
                                    onClicked: { root.open = false; sub.modelData.run() }
                                }
                            }
                        }
                    }
                }
            }
            Loader {
                active: !!root.handle
                width: parent.width
                sourceComponent: MenuList { width: col.width; handle: root.handle; onDone: root.open = false }
            }
        }
        }
        ScrollFade { id: fade; of: flick; scrolls: col.implicitHeight + 8 > root.tallest }
    }
}
