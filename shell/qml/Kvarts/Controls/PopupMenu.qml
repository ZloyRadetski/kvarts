import Quickshell
import QtQuick
import Kvarts 1.0
import "menukeys.js" as MenuKeys

// In-window cascading context / dropdown menu in the Kvarts style. The desktop, the file window and the menus of other
// programs (modules/AppMenus.qml) all use this one.
// Row spec:
//   { sep: true }
//   { heading: true, text: "Recent" }
//   { text: "Open", icon: "document-open", shortcut: "Enter", run: () => ... }
//   { text: "Open with", icon: "applications-other", submenu: [ { text: "VS Code", appIcon: "code", run: ... } ] }
//   { text: "Delete permanently…", icon: "edit-delete", shortcut: "Shift+Delete", danger: true, run: ... }
//   { text: "Show hidden", checked: true, shortcut: "Ctrl+H", run: ... }
//   { text: "Create", lazy: true }: its rows are asked for when it is opened: unfolding(row), answered with fill()
//   { text: "Notify", checkable: true, checked: false }: an empty box while it is off
//   { strip: true, submenu: [ { text: "Blue", appIcon: "folder-blue", run: ... }, ... ] }: buttons side by side in one row
// A submenu may have submenus of its own (`maxLevels` in all) and may be a function that returns its rows.
// Texts are plain text: a program or a file name cannot put markup into the menu.
Item {
    id: root
    property bool open: false
    property real anchorX: 0
    property real anchorY: 0
    property real anchorHeight: 0           // > 0: the menu of a button this tall; opens below it, or above when there is no room
    property var items: []
    property int menuWidth: 256             // a card is at least this wide …
    property int subMenuWidth: 236
    property int maxWidth: 0                // … and grows with its texts up to this (0: never grows)
    readonly property int maxLevels: 6

    // what is unfolded: [{ rows, row: index in the card before, y }], the first is the menu itself
    property var levels: []
    property var focused: []                // the chosen row of each level, -1 = none
    readonly property int level: levels.length - 1

    // `chosen`: the row that was picked, null when closed without a choice. Its `run` is called after this
    signal closed(var chosen)
    signal unfolding(var row)
    property int stripAt: 0                 // the button of the focused row, when that is a strip
    property var waiting: null              // the lazy row that was asked for: { lv, idx, byKey }

    visible: up
    property bool up: false                 // the first card is on the screen (also while it fades out)
    z: 150

    function show(x, y, list) {
        items = list || []
        anchorX = x
        anchorY = y
        open = false
        waiting = null
        for (let i = 0; i < cards.count; i++) cards.itemAt(i).reset()
        levels = [{ rows: items, row: -1, y: 0 }]
        focused = [-1]
        open = true
        keys.forceActiveFocus()
    }

    function close() { finish(null) }
    function finish(item) {
        if (!open) return
        open = false
        closed(item)
    }

    function usable(r) { return !!r && r.sep !== true && r.heading !== true && r.disabled !== true }
    function focusRow(lv, idx) {
        if (focused[lv] === idx && focused.length === levels.length) return
        const f = focused.slice(0, levels.length)
        while (f.length < levels.length) f.push(-1)
        f[lv] = idx
        focused = f
        stripAt = 0
    }
    function stripStep(r, delta) {
        for (let i = stripAt + delta; r && r.strip === true && i >= 0 && i < r.submenu.length; i += delta) if (usable(r.submenu[i])) { stripAt = i; return true }
        return false
    }
    function unfolds(r) { return !!r && r.strip !== true && (!!r.submenu || r.lazy === true) }
    // the rows of the lazy row that `is` tells; too late when the user has gone to another row
    function fill(is, rows) {
        const w = waiting
        const item = w && levels[w.lv] ? levels[w.lv].rows[w.idx] : null
        if (!open || !item || !is(item)) return
        waiting = null
        if (focused[w.lv] !== w.idx) return
        unfold(w.lv, w.idx, rows)
        if (w.byKey && level === w.lv + 1) step(1, -1)
    }
    function openSubmenu(lv, idx, byKey) {
        if (lv + 1 >= maxLevels || (levels[lv + 1] && levels[lv + 1].row === idx)) return
        const item = levels[lv].rows[idx]
        if (item.lazy) { closeSubmenu(lv); waiting = { lv: lv, idx: idx, byKey: byKey === true }; unfolding(item); return }
        unfold(lv, idx, typeof item.submenu === "function" ? item.submenu() : item.submenu)
        if (byKey && level === lv + 1) step(1, -1)
    }
    function unfold(lv, idx, rows) {
        if (!rows || rows.length === 0) { closeSubmenu(lv); return }
        levels = levels.slice(0, lv + 1).concat([{ rows: rows, row: idx, y: cards.itemAt(lv).rowY(idx) }])
        focused = focused.slice(0, lv + 1).concat([-1])
    }
    // everything unfolded from level `lv` goes
    function closeSubmenu(lv) {
        if (levels.length <= lv + 1) return
        levels = levels.slice(0, lv + 1)
        focused = focused.slice(0, lv + 1)
    }
    function trigger(lv, idx, byKey) {
        let item = levels[lv] ? levels[lv].rows[idx] : null
        if (item && item.strip === true) item = item.submenu[stripAt]
        if (!open || !usable(item)) return
        if (unfolds(item)) { openSubmenu(lv, idx, byKey); return }
        const fn = item.run
        finish(item)
        if (fn) fn()
    }
    function step(delta, from) {
        const rows = levels[level].rows
        const idx = MenuKeys.step(rows.length, from, delta, i => usable(rows[i]))
        if (idx >= 0) { focusRow(level, idx); cards.itemAt(level).reveal(idx) }
    }
    // up | down | left | right | home | end | enter | escape: for a menu whose keyboard is elsewhere; true = used
    function key(name) {
        if (!open) return false
        const at = focused[level] === undefined ? -1 : focused[level]
        if (name === "up") step(-1, at)
        else if (name === "down") step(1, at)
        else if (name === "home") step(1, -1)
        else if (name === "end") step(-1, -1)
        else if (name === "right") { const r = levels[level].rows[at]; if (unfolds(r)) trigger(level, at, true); else stripStep(r, 1) }
        else if (name === "left") { if (!stripStep(levels[level].rows[at], -1) && level > 0) closeSubmenu(level - 1) }
        else if (name === "enter") trigger(level, at, true)
        else if (name === "escape") { if (level > 0) closeSubmenu(level - 1); else close() }
        else return false
        return true
    }

    // the focus gone to another window: the menu would stay open in a window nobody is at
    readonly property bool windowActive: Window.active
    onWindowActiveChanged: if (!windowActive) close()

    Item {
        id: keys
        focus: root.open
        enabled: root.open
        Keys.onPressed: e => {
            const name = MenuKeys.name(e.key)
            if (name && root.key(name)) e.accepted = true
        }
    }

    // Dismiss backdrop: left-click dismisses; right-click passes through so a new menu opens immediately at the new cursor position
    MouseArea {
        anchors.fill: parent
        enabled: root.open
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        propagateComposedEvents: true
        onPressed: mouse => {
            root.close()
            if (mouse.button === Qt.RightButton) mouse.accepted = false
        }
    }

    // a card per level, made when first needed
    Repeater {
        id: cards
        model: root.maxLevels
        Loader {
            id: slot
            required property int index
            readonly property bool wanted: root.open && index < root.levels.length
            readonly property bool showing: !!item && item.fx.active
            readonly property bool pointed: !!item && item.pointed
            onShowingChanged: if (index === 0) root.up = showing
            property bool used: false
            onWantedChanged: if (wanted) used = true
            Connections { target: root; function onUpChanged() { if (!root.up && !root.open) slot.used = false } }
            active: index === 0 || used
            sourceComponent: Card { level: slot.index; before: slot.index > 0 ? cards.itemAt(slot.index - 1).item : null }
            function reset() { if (item) item.fx.reset() }
            function rowY(i) { return item ? item.rowY(i) : 0 }
            function reveal(i) { if (item) item.reveal(i) }
        }
    }

    component Card: Surface {
        id: card
        property int level: 0
        property var before: null               // the card this one unfolds from
        readonly property var here: root.levels[level] || null
        property var rows: []                   // kept while it fades out
        property real rowTop: 0
        onHereChanged: take()
        Component.onCompleted: take()
        function take() { if (here) { rows = here.rows; rowTop = here.y } }

        readonly property alias fx: cardFx
        readonly property bool shown: root.open && !!here
        readonly property bool pointed: pointer.hovered
        readonly property real calcH: Math.min(root.height - 16, col.implicitHeight + 10)
        readonly property real shownH: cardFx.stagger ? Math.max(36, Math.round(calcH * cardFx.revealFrac)) : calcH
        readonly property real baseY: {
            const fit = y => Math.max(8, Math.min(root.height - calcH - 8, y))
            if (level > 0) return fit(rowTop - 5)
            const below = root.anchorY + root.anchorHeight
            return fit(root.anchorHeight > 0 && below + calcH > root.height - 8 && root.anchorY - calcH >= 8 ? root.anchorY - calcH : below)
        }
        // a menu without icons and marks keeps no room for them
        readonly property bool marked: Array.from(rows || []).some(r => r.icon || r.appIcon || r.checkable || r.checked !== undefined)
        readonly property bool openRight: !before || before.x + before.width + width + 8 <= root.width
        readonly property int least: level === 0 ? root.menuWidth : root.subMenuWidth
        readonly property real wish: {
            let w = 0
            if (root.maxWidth > 0) for (let i = 0; i < rep.count; i++) { const r = rep.itemAt(i); if (r) w = Math.max(w, r.implicitWidth) }
            return w + 10
        }
        function rowY(i) { const r = rep.itemAt(i); return r ? r.mapToItem(root, 0, 0).y : y }
        function reveal(i) {
            const r = rep.itemAt(i)
            if (r) flick.contentY = fade.reveal(r.y, r.height)
        }

        visible: cardFx.active
        enabled: shown
        x: !before ? Math.max(8, Math.min(root.width - width - 8, root.anchorX))
           : openRight ? before.x + before.width + 2 : Math.max(8, before.x - width - 2)
        y: (cardFx.stagger && cardFx.reverseStagger) ? (baseY + calcH - shownH) : baseY
        width: Math.min(Math.ceil(Math.max(least, Math.min(root.maxWidth, wish))), root.width > 100 ? root.width - 16 : least)
        height: shownH
        clip: true
        material: "popup"

        HoverHandler { id: pointer }
        Fx {
            id: cardFx
            target: card
            shown: card.shown
            event: "menu"
            edge: {
                if (card.level > 0) return card.openRight ? "top-left" : "top-right"
                const topHalf = root.anchorY <= card.baseY + card.calcH / 2
                const leftHalf = root.anchorX <= card.x + card.width / 2
                return (topHalf ? "top-" : "bottom-") + (leftHalf ? "left" : "right")
            }
        }

        Timer { id: openTimer; interval: 90; property int row: -1; onTriggered: if (card.shown) root.openSubmenu(card.level, row) }
        Timer {
            id: closeTimer
            interval: 160
            // the pointer may have crossed other rows on its way into the submenu
            onTriggered: {
                for (let i = card.level + 1; i < cards.count; i++) if (cards.itemAt(i).pointed) return
                root.closeSubmenu(card.level)
            }
        }

        Flickable {
            id: flick
            anchors { fill: parent; margins: 5 }
            contentWidth: width
            contentHeight: col.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            // unfolding upwards: the rows next to the pointer are there first
            Binding on contentY {
                when: cardFx.stagger && cardFx.reverseStagger && cardFx.p < 0.999
                value: Math.max(0, col.implicitHeight - flick.height)
                restoreMode: Binding.RestoreBindingOrValue
            }

            Column {
                id: col
                width: parent.width
                spacing: 1

                Repeater {
                    id: rep
                    model: card.rows
                    delegate: MenuItemDelegate {
                        required property var modelData
                        required property int index
                        itemData: modelData
                        rowIndex: index
                        fxRef: cardFx
                        hasLead: card.marked
                        totalRows: card.rows ? card.rows.length : 1
                        pivotRow: {
                            const n = card.rows ? card.rows.length : 1
                            if (card.level > 0) return -1
                            if (n <= 1 || card.calcH <= 0) return 0
                            const rel = Math.max(0, Math.min(1, (root.anchorY - card.baseY) / card.calcH))
                            return Math.round(rel * (n - 1))
                        }
                        isFocused: root.focused[card.level] === index
                        isSubOpen: !!root.levels[card.level + 1] && root.levels[card.level + 1].row === index
                        onPointed: {
                            root.focusRow(card.level, index)
                            if (root.unfolds(modelData)) {
                                closeTimer.stop()
                                if (!isSubOpen) { openTimer.row = index; openTimer.restart() }
                            } else {
                                openTimer.stop()
                                if (root.level > card.level && !closeTimer.running) closeTimer.start()
                            }
                        }
                        onActivated: root.trigger(card.level, index, false)
                    }
                }
            }
        }
        ScrollFade { id: fade; of: flick; scrolls: col.implicitHeight + 10 > card.calcH }
    }

    // an icon of the icon theme, in its own colours
    component ThemeImage: Image {
        property string name: ""
        width: 16; height: 16
        sourceSize: Qt.size(32, 32)
        fillMode: Image.PreserveAspectFit
        asynchronous: Icons.apart(source)
        readonly property string viaTheme: name ? Icons.path(name) : ""
        source: viaTheme ? FilePick.url(viaTheme) : (name ? Quickshell.iconPath(name, true) : "")
    }

    component MenuItemDelegate: Item {
        id: mi
        property var itemData: ({})
        property int rowIndex: -1
        property var fxRef: null
        property bool hasLead: true
        property int totalRows: 1
        property int pivotRow: -1
        property bool isFocused: false
        property bool isSubOpen: false
        readonly property bool isSep: itemData.sep === true
        readonly property bool isHeading: itemData.heading === true
        readonly property bool isDisabled: itemData.disabled === true || isHeading
        readonly property bool isDanger: itemData.danger === true
        readonly property bool hasSub: root.unfolds(itemData)
        readonly property var strip: itemData.strip === true ? itemData.submenu : []
        readonly property bool isBox: itemData.checkable === true
        readonly property color fg: isDisabled ? Theme.faint : (isDanger ? Theme.redBright : Theme.inkBright)

        signal activated()
        signal pointed()
        Accessible.ignored: isSep
        Accessible.role: isHeading ? Accessible.StaticText : Accessible.MenuItem
        Accessible.name: itemData.text || ""
        Accessible.description: itemData.shortcut || ""
        Accessible.checkable: itemData.checkable === true || itemData.checked !== undefined
        Accessible.checked: itemData.checked === true
        Accessible.focused: isFocused
        Accessible.onPressAction: mi.activated()

        width: parent ? parent.width : 0
        height: isSep ? 9 : (isHeading ? 24 : 30)
        implicitWidth: isSep ? 0 : 8 + lead.width + 8 + Math.ceil(label.implicitWidth) + strip.length * 28 + (trailBox.width > 0 ? 20 : 8) + trailBox.width + 8
        opacity: (fxRef && fxRef.stagger) ? fxRef.itemOpacity(fxRef.p, rowIndex, totalRows, pivotRow) : 1
        scale: (fxRef && fxRef.stagger) ? fxRef.itemScale(fxRef.p, rowIndex, totalRows, pivotRow) : 1
        transformOrigin: Item.Center

        Rectangle {
            visible: mi.isSep
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 8; rightMargin: 8 }
            height: 1
            color: Theme.line
        }

        Cut {
            visible: !mi.isSep
            anchors.fill: parent
            size: Theme.radius * Style.row.radius
            fill: (mi.isDisabled ? Style.row : rowMa.pressed ? Style.row.press : mi.isFocused || mi.isSubOpen ? Style.row.hover : Style.row).fill
            Behavior on fill { ColorAnimation { duration: Anim.fast } }
            Glide { on: mi.isFocused && !mi.isDisabled; radius: Theme.radius * Style.row.radius }

            // Leading icon (symbolic Icon, appIcon Image, or checked mark)
            Item {
                id: lead
                anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
                width: mi.hasLead ? 18 : 0; height: 18

                Icon {
                    visible: Boolean(mi.itemData.icon) && !mi.itemData.appIcon && !mi.isBox
                    anchors.centerIn: parent
                    size: 16
                    name: mi.itemData.icon || ""
                    color: mi.isDisabled ? Theme.faint : (mi.isDanger ? Theme.redBright : Theme.ink)
                }

                ThemeImage {
                    visible: name !== "" && !mi.isBox
                    anchors.centerIn: parent
                    name: mi.itemData.appIcon || ""
                }

                CheckBox { visible: mi.isBox; checked: mi.itemData.checked === true; anchors.centerIn: parent }
                Icon {
                    visible: mi.itemData.checked === true && !mi.isBox && !mi.itemData.icon && !mi.itemData.appIcon
                    anchors.centerIn: parent
                    size: 14; name: "object-select"; color: Theme.inkBright
                }
            }

            // Label
            Text {
                id: label
                textFormat: Text.PlainText
                anchors {
                    left: lead.right; leftMargin: mi.strip.length > 0 ? buttons.width - lead.width + 6 : mi.hasLead ? 8 : 2
                    right: trailBox.left; rightMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                text: mi.itemData.text || (mi.isFocused && mi.strip[root.stripAt] ? mi.strip[root.stripAt].text : "")
                elide: Text.ElideRight
                color: mi.fg
                font.family: mi.isHeading ? Theme.fontMono : Theme.fontUi
                font.pixelSize: mi.isHeading ? Theme.fMicro : Theme.fBody
                font.capitalization: mi.isHeading ? Theme.caps : Font.MixedCase
                font.letterSpacing: mi.isHeading ? Theme.track : 0
            }

            // Right side: shortcut OR submenu chevron
            Item {
                id: trailBox
                anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                width: mi.hasSub ? 14 : (scTxt.visible ? scTxt.implicitWidth : 0)
                height: 18

                Text {
                    id: scTxt
                    visible: !mi.hasSub && Boolean(mi.itemData.shortcut)
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: mi.itemData.shortcut || ""
                    color: mi.isDisabled ? Theme.faint : Theme.dim
                    font.family: Theme.fontMono
                    font.pixelSize: Theme.fLabel
                }

                Text {
                    visible: mi.hasSub
                    anchors.centerIn: parent
                    text: "›"
                    color: mi.isDisabled ? Theme.faint : Theme.dim
                    font.family: Theme.fontMono
                    font.pixelSize: Theme.fRow
                }
            }

            MouseArea {
                id: rowMa
                anchors.fill: parent
                hoverEnabled: true
                enabled: !mi.isDisabled && mi.strip.length === 0
                cursorShape: mi.isDisabled ? Qt.ArrowCursor : Qt.PointingHandCursor
                onContainsMouseChanged: if (containsMouse) mi.pointed()
                onPositionChanged: mi.pointed()
                onClicked: mi.activated()
            }

            Row {
                id: buttons
                anchors { left: parent.left; leftMargin: 3; verticalCenter: parent.verticalCenter }
                Repeater {
                    model: mi.strip
                    Cut {
                        id: btn
                        required property var modelData
                        required property int index
                        readonly property bool current: mi.isFocused && root.stripAt === index
                        width: 28; height: 26
                        size: Theme.rTag
                        fill: current ? Style.row.hover.fill : Style.row.fill
                        opacity: modelData.disabled === true ? 0.4 : 1
                        line: current ? Theme.accent : "transparent"
                        ThemeImage { anchors.centerIn: parent; name: btn.modelData.appIcon || "" }
                        Icon { visible: Boolean(btn.modelData.icon); anchors.centerIn: parent; size: 16; name: btn.modelData.icon || ""; color: mi.fg }
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: btn.modelData.disabled !== true
                            cursorShape: Qt.PointingHandCursor
                            function here() { mi.pointed(); root.stripAt = btn.index }
                            onContainsMouseChanged: if (containsMouse) here()
                            onClicked: { here(); mi.activated() }
                        }
                    }
                }
            }
        }
    }
}
