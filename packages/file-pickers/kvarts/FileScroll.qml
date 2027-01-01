import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The body of every view: rows of any height, of which only the visible ones exist, and everything the pointer does
// with files (choosing, the frame, dragging inside the window and out of it, menus).
//
// A view gives `build()` -> { rows: [{ kind, y, h, cells: [{ i, e, x, w }], … }], tall } and `line`, the component that
// draws one row (it finds it in `parent.row`). A row without cells is a heading. The pointer's area lies under the rows,
// so what they contain (buttons, a name being typed) gets its own clicks.
// `gripAt(cell, x, y)` says whether that place of a cell is the file itself (its picture, its name): there an entry is taken
// hold of at once, chosen or not; on the empty rest of a row a frame begins.
Item {
    id: root
    required property var picker
    required property Words say
    required property var carrier              // the ExternalDrag, outside the views: one may be replaced under it
    property var build: () => ({ rows: [], tall: 0 })
    property Component line
    property bool active: visible
    property bool relaysOnPeek: false
    property var gripAt: (cell, x, y) => true
    readonly property bool oneClick: picker.isManager && Config.get("file_picker.one_click", false) === true
    property real inset: 0                     // the height of what is pinned over the top (a header)

    property var rows: []
    property real tall: 0
    property real scroll: 0
    readonly property real room: Math.max(0, tall - height)
    readonly property int hovered: press.hovered
    readonly property int dropAt: press.dropAt
    property bool sure: false            // Shift was held when the menu was asked for: it may offer what cannot be undone
    signal contextRequested(var entry, real gx, real gy)

    clip: true
    Accessible.role: Accessible.List
    Accessible.name: I18n.trc("place", "Files")

    // ---- the rows
    function relay() {
        if (gone) return
        if (!active || width <= 0) { stale = true; return }
        stale = false
        // what is at the top stays there, whatever changes around it
        let held = null
        if (scroll > 0) {
            for (let r = rowAt(scroll); r < rows.length && !held; r++) {
                if (rows[r].cells) held = { path: rows[r].cells[0].e.path, off: rows[r].y - scroll }
            }
        }
        const b = build()
        rows = b.rows
        tall = b.tall
        if (held && dirShown === picker.dir) {
            const r = rows.find(r => r.cells && r.cells.some(c => c.e.path === held.path))
            if (r) scroll = r.y - held.off
        } else if (dirShown !== picker.dir) scroll = 0
        dirShown = picker.dir
        scroll = Math.max(0, Math.min(room, scroll))
        thumbTimer.restart()
    }
    property bool stale: true
    property string dirShown: ""
    property bool gone: false                // a call put off may come when the view is no more
    Component.onDestruction: gone = true
    function later() { Qt.callLater(root.relay) }
    onActiveChanged: if (active && stale) relay()
    // the heads of the sections are words: they are laid again when the translation is read or the language changes
    Connections { target: I18n; function onDataChanged() { root.later() } }
    onWidthChanged: later()
    onHeightChanged: { scroll = Math.max(0, Math.min(room, scroll)); thumbTimer.restart() }
    onScrollChanged: thumbTimer.restart()
    Component.onCompleted: relay()
    // another tab is another picker: its files were read long ago, so nothing below would say that they changed
    onPickerChanged: relay()

    Timer {
        id: peekRelayTimer
        interval: 80
        onTriggered: root.relay()
    }
    Connections {
        target: root.picker
        function onEntriesChanged() { root.relay() }
        function onDirsFirstChanged() { root.later() }
        function onThumbSizeChanged() { root.later() }
        function onZoomChanged() { root.later() }
        function onPeekItems(updated, hasDimensions) {
            if (root.relaysOnPeek && hasDimensions) peekRelayTimer.restart()
            if (root.picker.viewMode === "grid" && root.rows.length > 0) {
                for (let r = Math.max(0, root.first - 2); r <= Math.min(root.rows.length - 1, root.last + 4); r++) {
                    for (const c of root.rows[r].cells || []) {
                        if (c.e.is_dir && updated[c.e.path] && (updated[c.e.path].pics || []).length > 0) {
                            thumbTimer.restart()
                            return
                        }
                    }
                }
            }
        }
        function onRevealRequested(index) { Qt.callLater(root.reveal, index) }
    }

    // the last row that begins at or above y
    function rowAt(y) {
        let lo = 0, hi = rows.length - 1
        while (lo < hi) {
            const mid = (lo + hi + 1) >> 1
            if (rows[mid].y <= y) lo = mid
            else hi = mid - 1
        }
        return Math.max(0, lo)
    }
    readonly property int first: rows.length ? rowAt(scroll) : 0
    readonly property int last: rows.length ? rowAt(scroll + height) : -1

    // the drawn rows are used again for others while one scrolls
    property int pool: 0
    onLastChanged: pool = Math.max(pool, last - first + 1)
    onFirstChanged: pool = Math.max(pool, last - first + 1)

    // the pointer
    MouseArea {
        id: press
        anchors.fill: parent
        anchors.rightMargin: bar.visible ? bar.width : 0
        enabled: root.picker.renamingPath === ""
        hoverEnabled: true
        preventStealing: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton | Qt.BackButton | Qt.ForwardButton

        property int hovered: -1
        property int dropAt: -1
        property bool framing: false
        property bool carrying: false
        property var carried: []
        property bool gripped: false
        property bool handedOff: false        // the drag went on in the system: the rest of this press is not ours
        property bool fromArchive: false      // where the drag began: another tab may be shown by now
        property bool moved: false
        property real startX: 0               // the frame begins at a place of the page, not of the window
        property real startY: 0
        property real curX: 0
        property real curY: 0
        property var before: []

        function indexAt(mx, my) {
            if (my < root.inset || !root.rows.length) return -1
            const y = my + root.scroll
            const r = root.rows[root.rowAt(y)]
            if (!r || !r.cells || y > r.y + r.h) return -1
            const c = r.cells.find(c => mx >= c.x && mx < c.x + c.w)
            return c ? c.i : -1
        }
        function cellAt(mx, my) {
            if (my < root.inset || !root.rows.length) return null
            const y = my + root.scroll
            const r = root.rows[root.rowAt(y)]
            if (!r || !r.cells || y > r.y + r.h) return null
            const c = r.cells.find(c => mx >= c.x && mx < c.x + c.w)
            return c ? { c: c, on: root.gripAt(c, mx - c.x, y - r.y) } : null
        }
        readonly property bool overFile: hoverOn && hovered >= 0
        property bool hoverOn: false
        cursorShape: root.oneClick && overFile && !carrying && !framing ? Qt.PointingHandCursor : Qt.ArrowCursor
        function entryAt(i) { return i >= 0 ? root.picker.entries[i] || null : null }

        function frame() {
            const x1 = Math.min(startX, curX), x2 = Math.max(startX, curX)
            const y1 = Math.min(startY, curY + root.scroll), y2 = Math.max(startY, curY + root.scroll)
            const got = before.slice()
            const have = {}
            for (const p of got) have[p] = true
            for (const r of root.rows) {
                if (!r.cells || r.y + r.h < y1 || r.y > y2) continue
                for (const c of r.cells) if (c.x + c.w >= x1 && c.x <= x2 && !have[c.e.path]) got.push(c.e.path)
            }
            root.picker.select(got, got.length > 0 ? got[got.length - 1] : "", -1)
        }

        onExited: hovered = -1
        onWheel: wheel => {
            if (wheel.modifiers & Qt.ControlModifier) { root.picker.zoomBy(wheel.angleDelta.y > 0 ? 0.15 : -0.15); return }
            const by = wheel.pixelDelta.y !== 0 ? wheel.pixelDelta.y : wheel.angleDelta.y * 0.5
            root.scroll = Math.max(0, Math.min(root.room, root.scroll - by))
            hovered = indexAt(wheel.x, wheel.y)
            if (framing) frame()
        }
        onPressed: mouse => {
            handedOff = moved = framing = carrying = false
            dropAt = -1
            if (mouse.button !== Qt.LeftButton || !root.picker.multiple) return
            startX = curX = mouse.x
            startY = mouse.y + root.scroll
            curY = mouse.y
            const p = root.picker
            fromArchive = p.archive !== ""
            const under = cellAt(mouse.x, mouse.y)
            const sel = p.selectedPaths || []
            const chosen = !!under && sel.indexOf(under.c.e.path) >= 0
            gripped = !!under && p.isManager && !p.isTrash && !(mouse.modifiers & Qt.ShiftModifier) && (chosen || under.on)
            // one that is not chosen is carried alone, or with the others when Ctrl is held
            carried = !gripped ? [] : chosen ? sel.slice() : mouse.modifiers & Qt.ControlModifier ? sel.concat([under.c.e.path]) : [under.c.e.path]
            before = mouse.modifiers & Qt.ControlModifier ? sel.slice() : []
        }
        onPositionChanged: mouse => {
            if (handedOff) return
            hovered = indexAt(mouse.x, mouse.y)
            if (root.oneClick) { const u = cellAt(mouse.x, mouse.y); hoverOn = !!u && u.on }
            if (!(mouse.buttons & Qt.LeftButton) || !root.picker.multiple) return
            curX = Math.max(0, Math.min(width, mouse.x))
            curY = Math.max(0, Math.min(height, mouse.y))
            const far = Math.abs(curX - startX) + Math.abs(curY + root.scroll - startY)
            if (!gripped) {
                if (!framing && far > 6) framing = moved = true
                if (framing) frame()
                return
            }
            const wp = mapToItem(null, mouse.x, mouse.y)
            const copy = root.copies(mouse)
            if (!carrying && far > 8) {
                carrying = moved = true
                if ((root.picker.selectedPaths || []).indexOf(carried[carried.length - 1]) < 0) root.picker.select(carried, carried[carried.length - 1], -1)
                root.picker.beginDrag(carried, copy, wp.x, wp.y)
            }
            if (!carrying) return
            const win = root.Window.window
            // other programs cannot take a file out of an archive: it stays in the window
            // and the shelf over the window is another window too
            if (win && !fromArchive && carried.length > 0
                && (wp.x < 0 || wp.y < 0 || wp.x > win.width || wp.y > win.height || Shelf.under(win, wp.x, wp.y))) {
                const thumbs = (root.picker.dragItems || []).slice()
                const cp = root.picker.dragCopy
                root.picker.endDrag()
                carrying = gripped = false
                dropAt = -1
                handedOff = true
                root.carrier.start(carried, thumbs, cp)
                return
            }
            root.picker.updateDrag(wp.x, wp.y, copy)
            const inside = mouse.x >= 0 && mouse.x <= width && mouse.y >= 0 && mouse.y <= height
            const e = inside ? entryAt(hovered) : null
            const next = e && e.is_dir && carried.indexOf(e.path) < 0 ? hovered : -1
            if (next === dropAt) return
            const old = entryAt(dropAt)
            dropAt = next
            if (next >= 0) root.picker.setDragTarget({ kind: "dir", path: e.path, label: e.name })
            else if (old && root.picker.dragTarget && root.picker.dragTarget.path === old.path) root.picker.setDragTarget(null)
        }
        onReleased: mouse => {
            if (carrying) {
                const wp = mapToItem(null, mouse.x, mouse.y)
                root.picker.finishDrag(wp.x, wp.y, root.copies(mouse))
            }
            framing = carrying = gripped = false
            dropAt = -1
        }
        onCanceled: {
            if (carrying) root.picker.endDrag()
            framing = carrying = gripped = false
            dropAt = -1
        }
        onClicked: mouse => {
            const p = root.picker
            if (mouse.button === Qt.BackButton) { p.goBack(); return }
            if (mouse.button === Qt.ForwardButton) { p.goForward(); return }
            if (moved) { moved = false; return }
            const i = indexAt(mouse.x, mouse.y)
            const e = entryAt(i)
            if (mouse.button === Qt.MiddleButton) {
                if (e && e.is_dir && p.isManager) p.openInNewTab(e.path)
                return
            }
            if (mouse.button === Qt.RightButton) {
                if (e && (p.selectedPaths || []).indexOf(e.path) < 0) p.select([e.path], e.path, i)
                const at = mapToItem(root, mouse.x, mouse.y)
                root.sure = (mouse.modifiers & Qt.ShiftModifier) !== 0
                if (p.isManager) root.contextRequested(e, at.x, at.y)
                return
            }
            if (!e) p.select([], "", -1)
            else if (p.multiple && (mouse.modifiers & Qt.ShiftModifier)) p.selectRange(i)
            else if (p.multiple && (mouse.modifiers & Qt.ControlModifier)) p.toggleSelect(e.path, i)
            else {
                p.select([e.path], e.path, i)
                const u = root.oneClick ? cellAt(mouse.x, mouse.y) : null
                if (u && u.on) p.activate(e)
            }
        }
        onDoubleClicked: mouse => {
            const u = mouse.button === Qt.LeftButton ? cellAt(mouse.x, mouse.y) : null
            if (u && !(root.oneClick && u.on)) root.picker.activate(u.c.e)
        }
    }

    Item {
        y: -Math.round(root.scroll)
        width: parent.width
        Repeater {
            model: Slots { wanted: root.pool }
            Loader {
                required property int index
                readonly property int at: root.pool > 0 ? root.first + ((index - root.first) % root.pool + root.pool) % root.pool : -1
                readonly property var row: at <= root.last ? root.rows[at] || null : null
                visible: row !== null
                y: row ? row.y : 0
                width: root.width; height: row ? row.h : 0
                sourceComponent: root.line
            }
        }
    }

    // a click outside a name being typed puts it back
    MouseArea {
        visible: root.picker.renamingPath !== ""
        anchors.fill: parent
        z: -1
        acceptedButtons: Qt.AllButtons
        onPressed: root.picker.cancelInlineRename()
    }

    // ---- keys
    function cellOf(index) {
        for (const r of rows) {
            if (!r.cells) continue
            const c = r.cells.find(c => c.i === index)
            if (c) return { row: r, cell: c }
        }
        return null
    }
    function reveal(index) {
        const at = cellOf(index)
        if (!at) return
        // the first entries bring the head of the page with them
        const top = rows.find(r => r.cells) === at.row ? 0 : at.row.y - inset - 8
        if (scroll > top) scroll = Math.max(0, top)
        else if (scroll + height < at.row.y + at.row.h + 8) scroll = Math.min(room, at.row.y + at.row.h + 8 - height)
    }
    function focusedIndex() { return picker.entries.findIndex(e => e.path === picker.focusedPath) }
    function choose(index, extend) {
        const e = picker.entries[index]
        if (!e) return
        if (extend && picker.multiple) picker.selectRange(index)
        else picker.select([e.path], e.path, index)
        reveal(index)
    }
    // dx: along the entries, dy: by rows, to the nearest one above or below
    function step(dx, dy, extend) {
        const n = picker.entries.length
        if (n === 0) return
        const now = focusedIndex()
        if (now < 0) { choose(dx + dy >= 0 ? 0 : n - 1, false); return }
        if (dy === 0) { choose(Math.max(0, Math.min(n - 1, now + dx)), extend); return }
        const at = cellOf(now)
        if (!at) return
        const lines = rows.filter(r => r.cells)
        const to = lines[Math.max(0, Math.min(lines.length - 1, lines.indexOf(at.row) + dy))]
        const mid = at.cell.x + at.cell.w / 2
        let best = to.cells[0]
        for (const c of to.cells) if (Math.abs(c.x + c.w / 2 - mid) < Math.abs(best.x + best.w / 2 - mid)) best = c
        choose(best.i, extend)
    }
    function page(way, extend) {
        const lines = rows.filter(r => r.cells)
        if (lines.length) step(0, way * Math.max(1, Math.floor(height / lines[lines.length - 1].h) - 1), extend)
    }
    // the menu of the entry that has the keys, at its place; of the folder when there is none
    // what cannot be changed here cannot be moved away either
    function copies(mouse) { return (mouse.modifiers & Qt.ControlModifier) !== 0 || (picker.fixed && picker.archive === "") }
    function menuByKey() {
        sure = false
        const at = cellOf(focusedIndex())
        if (!at) { contextRequested(null, 24, inset + 24); return }
        reveal(at.cell.i)
        if (picker.selectedPaths.indexOf(at.cell.e.path) < 0) picker.select([at.cell.e.path], at.cell.e.path, at.cell.i)
        contextRequested(at.cell.e, at.cell.x + Math.min(48, at.cell.w / 2), at.row.y - scroll + Math.min(at.row.h, 32))
    }
    function activateFocused() {
        const e = picker.entryByPath(picker.focusedPath)
        if (e) picker.activate(e)
    }

    // ---- thumbnails & peek: of what is seen and a little further
    Timer {
        id: thumbTimer
        interval: 60
        onTriggered: {
            if (!root.active || !root.rows.length) return
            const want = []
            const wantPeek = []
            const add = p => { if (!root.picker.thumbOf(p)) want.push(p) }
            const grid = root.picker.viewMode === "grid"
            const rMin = Math.max(0, root.first - 2)
            const rMaxThumb = Math.min(root.rows.length - 1, root.last + 4)
            const rMaxPeek = Math.min(root.rows.length - 1, root.last + 6)
            for (let r = rMin; r <= rMaxPeek; r++) {
                for (const c of root.rows[r].cells || []) {
                    const e = c.e
                    const known = root.picker.peekOf(e.path)
                    if (!known && (e.is_dir || e.kind === "image" || (grid && e.kind === "text") || (e.kind === "video" && root.picker.videoThumbs))) {
                        wantPeek.push(e.path)
                    }
                    if (r <= rMaxThumb) {
                        if (e.is_dir) {
                            if (known && grid) (known.pics || []).forEach(add)
                        } else if (!e.thumb && (e.kind === "image" || (e.kind === "video" && root.picker.videoThumbs))) add(e.path)
                    }
                }
            }
            if (wantPeek.length > 0 && root.picker.requestPeek) root.picker.requestPeek(wantPeek)
            if (want.length > 0) root.picker.requestThumbs(want)
        }
    }

    Rectangle {     // own: the frame around what is being chosen
        visible: press.framing
        z: 20
        x: Math.min(press.startX, press.curX)
        y: Math.min(press.startY - root.scroll, press.curY)
        width: Math.abs(press.curX - press.startX)
        height: Math.abs(press.curY + root.scroll - press.startY)
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
        border.width: Theme.border; border.color: Theme.accent
    }

    Item {      // the scroll bar
        id: bar
        visible: root.room > 2
        z: 16
        anchors { top: parent.top; topMargin: root.inset; bottom: parent.bottom; right: parent.right }
        width: 10
        readonly property real thumb: Math.max(24, height * root.height / Math.max(1, root.tall))
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: grab.containsMouse || grab.pressed ? 6 : 4
            height: parent.thumb
            y: root.room > 0 ? root.scroll / root.room * (parent.height - height) : 0
            color: grab.containsMouse || grab.pressed ? Theme.dim : Theme.plate
        }
        MouseArea {
            id: grab
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: true
            function to(my) { root.scroll = Math.max(0, Math.min(1, (my - bar.thumb / 2) / Math.max(1, bar.height - bar.thumb))) * root.room }
            onPressed: mouse => to(mouse.y)
            onPositionChanged: mouse => { if (pressed) to(mouse.y) }
        }
    }
}
