import QtQuick
import QtQuick.Effects
import Quickshell.Io
import Kvarts 1.0
import Kvarts.Controls 1.0
import "optionSource.js" as OptionSource
import "widgetGrid.js" as WidgetGrid

// Desktop widgets of one monitor and the editor of their layout (docs/WIDGETS.md). The widgets are packages
// (packages/widgets); where they stand is `desktop.widgets`, a value per monitor.
//
// A place is kept in cells of a grid whose lines cross in the middle of the screen's free area, counted from the
// nearest edge or from the middle on each axis (ax = left|center|right, ay = top|center|bottom), so it
// survives a change of resolution. A widget may be put over the edge of the screen or under the panel (`out`).
//
// While it is edited the desktop is drawn smaller (`viewK`, `viewX`, `viewY`: Wallpaper.qml moves everything by them) and
// WidgetEditor.qml lies around it at full size. X-ray draws the real layers of the desktop apart.
Item {
    id: desk
    property var screen
    property string picture                  // path of the wallpaper on screen, "" while it changes
    property bool editing: false
    // asked for from outside (Settings): the desktop of the screen the pointer is on starts it and lets go of the request,
    // so that opening another popup does not end the editor
    readonly property bool asked: Shell.isOpen("widget_editor")
    onAskedChanged: {
        const to = Shell.output || Windows.pointerOutput
        if (!asked || !screen || to !== "" && to !== screen.name) return
        editing = true
        Shell.close("widget_editor")
    }
    property bool anyBehind: false
    property bool asking: false              // the editor asks a question: its keys wait

    readonly property int cell: 24

    // ---- the colours of the wallpaper (kvarts-cutout palette), for widgets that follow it: { dominant, accent, light, dark }.
    // The last answer stays while the next picture is worked out; nothing runs while no widget asks for it.
    property var palette: ({})
    property int paletteUsers: 0
    // ---- text with no plate under it: dark or light by how bright the wallpaper is in that place (the palette's `tones`,
    // a 32x32 grid of the picture), worked out again only for another picture or another place
    readonly property string inkMode: Config.get("desktop.widget_ink", "auto", screen)
    function light(c) { return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b }
    readonly property color lightInk: light(Theme.inkBright) > light(Theme.paper) ? Theme.inkBright : Theme.paper
    readonly property color darkInk: light(Theme.inkBright) > light(Theme.paper) ? Theme.paper : Theme.inkBright
    // the picture covers the screen and is cut at the edges (PreserveAspectCrop)
    function brightAt(rect) {
        const t = palette.tones, size = palette.size
        if (!t || !size || width <= 0 || height <= 0) return false
        const k = Math.max(width / size[0], height / size[1])
        const w = size[0] * k, h = size[1] * k, n = 32
        const at = (v, from, len) => Math.max(0, Math.min(n - 1, Math.floor((v - from) / len * n)))
        const l = at(rect.x, (width - w) / 2, w), r = at(rect.x + rect.width - 1, (width - w) / 2, w)
        const u = at(rect.y, (height - h) / 2, h), d = at(rect.y + rect.height - 1, (height - h) / 2, h)
        let sum = 0
        for (let j = u; j <= d; j++) for (let i = l; i <= r; i++) sum += t[j * n + i]
        return sum / ((r - l + 1) * (d - u + 1)) > 140
    }
    property string paletteFor: ""
    readonly property string paletteWant: paletteUsers > 0 && picture ? picture : ""
    onPaletteWantChanged: nextPalette()
    function nextPalette() {
        if (colorist.running || !paletteWant || paletteWant === paletteFor) return
        paletteFor = paletteWant
        colorist.answer = null
        colorist.command = ["kvarts-cutout", "palette", paletteWant]
        colorist.running = true
    }
    Process {
        id: colorist
        property var answer
        stdout: SplitParser { onRead: line => { try { colorist.answer = JSON.parse(line) } catch (e) { colorist.answer = null } } }
        onExited: {
            if (answer && answer.dominant && desk.paletteFor === desk.paletteWant) desk.palette = answer
            else if (desk.paletteFor !== desk.paletteWant) desk.paletteFor = ""
            desk.nextPalette()
        }
    }
    readonly property var installed: Config.get("widgets", ({}))
    // for the colour options that follow the theme; a colour property signals only when it really changes
    readonly property var themeColors: ({ "accent": String(Theme.accent), "ink-bright": String(Theme.inkBright), "ink": String(Theme.ink),
        "dim": String(Theme.dim), "gold": String(Theme.gold), "red": String(Theme.red), "paper": String(Theme.paper), "well": String(Theme.well) })

    // ---- the free area: the screen without the panel
    readonly property string panelKey: "panels." + Config.get("slots.panel.package", "kvarts", screen)
    readonly property string panelPos: Config.get(panelKey + ".position", "bottom", screen)
    readonly property int panelZone: Config.get(panelKey + ".thickness", 48, screen) + Config.get(panelKey + ".edge_gap", 8, screen)

    readonly property real areaLeft: panelPos === "left" ? panelZone : 0
    readonly property real areaTop: panelPos === "top" ? panelZone : 0
    readonly property real areaRight: width - (panelPos === "right" ? panelZone : 0)
    readonly property real areaBottom: height - (panelPos === "bottom" ? panelZone : 0)

    // ---- the grid
    readonly property var grid: WidgetGrid.geometry(width, height, panelPos, panelZone, cell)
    readonly property real midX: grid.midX
    readonly property real midY: grid.midY
    readonly property real gridLeft: grid.left
    readonly property real gridRight: grid.right
    readonly property real gridTop: grid.top
    readonly property real gridBottom: grid.bottom

    function clamp(v, lo, hi) { return Math.max(lo, Math.min(Math.max(lo, hi), v)) }

    // ---- the desktop made smaller, in the room that the editor leaves
    property Item overlay: null              // WidgetEditor.qml, only while it is there
    readonly property int sideW: Math.round(clamp(width * 0.22, 340, 420))
    readonly property int headH: Theme.ctlH + 6
    readonly property int stripH: 100
    readonly property var view: WidgetGrid.fit(width, height, areaLeft + Theme.s3, areaTop + 2 * Theme.s3 + headH,
        areaRight - areaLeft - sideW - 3 * Theme.s3, areaBottom - areaTop - headH - stripH - 4 * Theme.s3)
    property real shrink: editing ? 1 : 0
    Behavior on shrink { NumberAnimation { duration: Anim.ms(340); easing.type: Easing.OutCubic } }
    readonly property real viewK: 1 + (view.k - 1) * shrink
    readonly property real viewX: view.x * shrink
    readonly property real viewY: view.y * shrink
    readonly property real px: 1 / viewK     // one pixel of the screen, for the lines and handles of the editor
    function toWindow(x, y) { return Qt.point(viewX + x * viewK, viewY + y * viewK) }
    function fromWindow(p) { return Qt.point((p.x - viewX) / viewK, (p.y - viewY) / viewK) }

    // ---- X-ray: sheet 0 the wallpaper, 1 the widgets behind the subject, 2 the subject, 3 the widgets in front
    property bool xray: false
    property real apart: editing && xray ? 1 : 0
    Behavior on apart { NumberAnimation { duration: Anim.ms(420); easing.type: Easing.InOutCubic } }
    // the stack turns away from the pointer over it, and back when the pointer leaves
    property real swayX: 0
    property real swayY: 0
    Behavior on swayX { NumberAnimation { duration: Anim.ms(450); easing.type: Easing.OutCubic } }
    Behavior on swayY { NumberAnimation { duration: Anim.ms(450); easing.type: Easing.OutCubic } }
    function sway() {
        if (hand) return                     // the layer a widget is carried to must not slide away
        const on = editing && xray && Anim.on && pointer.hovered && width > 0 && height > 0
        swayX = on ? clamp(1 - 2 * pointer.point.position.x / width, -1, 1) : 0
        swayY = on ? clamp(1 - 2 * pointer.point.position.y / height, -1, 1) : 0
    }
    onXrayChanged: sway()
    onHandChanged: sway()
    function sheetMatrix(i, x0, y0) { const m = WidgetGrid.sheetRows(WidgetGrid.sheet(i, apart, width, height, swayX, swayY), x0, y0); return Qt.matrix4x4(...m) }
    function onSheet(i, x, y) { const p = WidgetGrid.onSheet(WidgetGrid.sheet(i, apart, width, height, swayX, swayY), x, y); return toWindow(p.x, p.y) }
    // ---- the model: kept in step with the stored value without rebuilding the widgets that stay
    readonly property string stored: Config.get("desktop.widgets", "[]", screen)
    property string written: ""
    ListModel { id: items }
    onStoredChanged: load()
    Component.onCompleted: load()
    function load() {
        if (stored !== written) show(stored)
    }
    function show(json) {
        written = json
        let list = []
        try { list = JSON.parse(json) } catch (e) { console.warn("desktop.widgets:", e) }
        if (!Array.isArray(list)) list = []
        list = list.filter(e => e && e.uid && e.kind)
        for (let i = items.count - 1; i >= 0; i--)
            if (!list.some(e => e.uid === items.get(i).uid)) items.remove(i)
        for (const e of list) {
            const row = { uid: String(e.uid), kind: String(e.kind), ax: e.ax || "center", ay: e.ay || "center",
                          cx: Number(e.cx) || 0, cy: Number(e.cy) || 0, cw: Number(e.cw) || 8, ch: Number(e.ch) || 4, behind: e.behind !== false, out: e.out === true }
            let at = -1
            for (let i = 0; i < items.count; i++) if (items.get(i).uid === row.uid) { at = i; break }
            const to = list.indexOf(e)
            if (at < 0) items.insert(Math.min(to, items.count), row)
            else {
                if (at !== to && to < items.count) items.move(at, to, 1)
                items.set(Math.min(to, items.count - 1), row)
            }
        }
        tally()
    }
    function save() {
        const list = []
        for (let i = 0; i < items.count; i++) {
            const e = items.get(i)
            list.push(Object.assign({ uid: e.uid, kind: e.kind, ax: e.ax, ay: e.ay, cx: e.cx, cy: e.cy, cw: e.cw, ch: e.ch, behind: e.behind }, e.out ? { out: true } : {}))
        }
        const next = JSON.stringify(list)
        if (next === written) return
        past = past.concat([written]).slice(-100)
        future = []
        written = next
        Config.set("desktop.widgets", written, screen)
        tally()
    }

    function replace(json) {
        if (json === written) return
        past = past.concat([written]).slice(-100)
        future = []
        show(json)
        Config.set("desktop.widgets", json, screen)
    }

    // ---- undo and redo: the layouts before and after the one on screen
    property var past: []
    property var future: []
    function undo() { step(past, future, l => past = l, l => future = l) }
    function redo() { step(future, past, l => future = l, l => past = l) }
    function step(from, to, setFrom, setTo) {
        if (!from.length || dragging) return
        const next = from[from.length - 1]
        setFrom(from.slice(0, -1))
        setTo(to.concat([written]))
        show(next)
        Config.set("desktop.widgets", next, screen)
    }
    // another profile has its own layout
    readonly property string profile: Config.profile
    onProfileChanged: { past = []; future = [] }
    Shortcut { sequences: ["Ctrl+Z"]; enabled: desk.editing && !desk.asking; onActivated: desk.undo() }
    Shortcut { sequences: ["Ctrl+Y", "Ctrl+Shift+Z"]; enabled: desk.editing && !desk.asking; onActivated: desk.redo() }
    // one step back at a time
    Shortcut { sequences: ["Escape"]; enabled: desk.editing && !desk.asking; onActivated: if (desk.opened) desk.opened = ""; else if (desk.xray) desk.xray = false; else desk.editing = false }
    Shortcut { sequences: ["Delete"]; enabled: desk.editing && !desk.asking && desk.selected !== ""; onActivated: desk.remove(desk.indexOf(desk.selected)) }
    // ---- the two layers of widgets, the topmost first: [{ uid, kind }]
    property var front: []
    property var back: []
    function tally() {
        const f = [], b = []
        for (let i = items.count - 1; i >= 0; i--) { const e = items.get(i); (e.behind ? b : f).push({ uid: e.uid, kind: e.kind }) }
        front = f; back = b
        anyBehind = b.length > 0
        if (selected && indexOf(selected) < 0) selected = ""
    }
    function indexOf(uid) { for (let i = 0; i < items.count; i++) if (items.get(i).uid === uid) return i; return -1 }
    function nameOf(kind) { return installed[kind] ? installed[kind].name : kind }
    function hasOptions(kind) { return !!(installed[kind] && installed[kind].options && installed[kind].options.length) }
    // into a layer, `at` places from its top; at < 0: to the top, or where it is when that is its layer already
    function setLayer(uid, behind, at) {
        const i = indexOf(uid)
        if (i < 0 || at < 0 && items.get(i).behind === behind) return
        const rest = l => l.map(e => e.uid).filter(u => u !== uid)
        const list = rest(behind ? back : front), other = rest(behind ? front : back)
        const own = (behind ? back : front).findIndex(e => e.uid === uid)
        list.splice(at < 0 ? 0 : own >= 0 && own < at ? at - 1 : at, 0, uid)
        const order = (behind ? other.concat(list) : list.concat(other)).reverse()
        items.setProperty(i, "behind", behind)
        order.forEach((u, to) => { const from = indexOf(u); if (from !== to) items.move(from, to, 1) })
        save()
    }

    // ---- a widget carried by its name: on the X-ray, in the list of layers, or a new one from the panel.
    // `hand`: { uid ("" = new), kind, cols, rows, front, x, y (in the window) }; `landing`: { layer: "front" | "behind" | "remove", at } or null
    property var hand: null
    property var landing: null
    function carry(what, p) {
        hand = Object.assign({}, what, { x: p.x, y: p.y })
        if (!what.uid && !xray) {
            const w = what.cols * cell, h = what.rows * cell, c = fromWindow(p)
            const over = p.x >= viewX && p.y >= viewY && p.x <= viewX + width * viewK && p.y <= viewY + height * viewK
            if (over) aim("", Qt.rect(c.x - w / 2, c.y - h / 2, w, h), true)
            dragging = over
            landing = over ? { layer: what.front ? "front" : "behind", at: -1 } : overlay.landingAt(p, false)
            return
        }
        landing = overlay.landingAt(p, what.uid !== "")
    }
    function letGo() {
        const h = hand, to = landing, placed = dragging
        hand = null; landing = null; settle()
        if (!h || !to) return
        if (to.layer === "remove") remove(indexOf(h.uid))
        else if (h.uid) setLayer(h.uid, to.layer === "behind", to.at)
        else if (placed) insert(h.kind + "-" + Date.now().toString(36), h.kind, target, to.layer === "front")
        else add(h.kind, h.cols, h.rows, to.layer === "front")
    }

    // ---- where things are
    function rectOf(e) { return WidgetGrid.rect(grid, e) }
    function others(uid) {
        const out = []
        for (let i = 0; i < items.count; i++) if (items.get(i).uid !== uid) out.push(rectOf(items.get(i)))
        return out
    }
    function free(r, uid) {
        return !others(uid).some(o => r.x < o.x + o.width && o.x < r.x + r.width && r.y < o.y + o.height && o.y < r.y + r.height)
    }

    // ---- moving and resizing: the widget follows the pointer, a shadow shows where it will land
    property bool dragging: false
    property rect target
    property string selected: ""             // the widget the editor's buttons belong to
    property string opened: ""               // the widget whose settings are open in the panel; they follow the selection
    onSelectedChanged: if (opened) { const i = indexOf(selected); opened = i >= 0 && hasOptions(items.get(i).kind) ? selected : "" }
    property var guidesX: []
    property var guidesY: []
    function aim(uid, r, snap) {
        const w = snap ? Math.round(r.width / cell) * cell : r.width
        const h = snap ? Math.round(r.height / cell) * cell : r.height
        const x = snap ? midX + Math.round((r.x - midX) / cell) * cell : r.x
        const y = snap ? midY + Math.round((r.y - midY) / cell) * cell : r.y
        // Alt drags off the grid; a place is still stored in whole cells, so the shadow shows that cell
        const far = WidgetGrid.reach(grid, w, h, true)
        target = Qt.rect(clamp(x, far[0], far[2]), clamp(y, far[1], far[3]), w, h)
        const gx = [], gy = [], o = others(uid)
        const near = (a, b) => Math.abs(a - b) < 1
        if (near(target.x + w / 2, midX)) gx.push(midX)
        if (near(target.y + h / 2, midY)) gy.push(midY)
        for (const q of o) {
            for (const a of [target.x, target.x + w]) for (const b of [q.x, q.x + q.width]) if (near(a, b)) gx.push(a)
            for (const a of [target.y, target.y + h]) for (const b of [q.y, q.y + q.height]) if (near(a, b)) gy.push(a)
        }
        // a new array always signals, and every move of the pointer gets here: touch them only when they differ
        if (String(gx) !== String(guidesX)) guidesX = gx
        if (String(gy) !== String(guidesY)) guidesY = gy
    }
    function settle() { dragging = false; guidesX = []; guidesY = [] }
    // the widget lands on the shadow
    function drop(index) {
        settle()
        const p = anchored(target), e = items.get(index)
        if (Object.keys(p).every(k => e[k] === p[k])) return
        for (const k in p) items.setProperty(index, k, p[k])
        save()
    }
    function anchored(r) { return WidgetGrid.anchored(grid, r.x, r.y, r.width, r.height) }
    // the next widget up (step 1) or down (-1) that shares some ground with this one, in the same layer
    function neighbour(index, step) {
        if (index < 0 || index >= items.count) return -1        // its widget is just being removed
        const e = items.get(index), r = rectOf(e)
        for (let i = index + step; i >= 0 && i < items.count; i += step) {
            const o = rectOf(items.get(i))
            if (items.get(i).behind === e.behind && r.x < o.x + o.width && o.x < r.x + r.width && r.y < o.y + o.height && o.y < r.y + r.height) return i
        }
        return -1
    }
    function restack(index, step) {
        const to = neighbour(index, step)
        if (to < 0) return
        items.move(index, to, 1)
        save()
    }

    // the first free place, row by row from the upper part of the screen
    function add(kind, cols, rows, front) {
        const uid = kind + "-" + Date.now().toString(36)
        const w = cols * cell, h = rows * cell
        const starts = [midY - Math.floor((midY - gridTop) / cell / 2) * cell, gridTop]
        for (const from of starts)
            for (let y = from; y + h <= gridBottom; y += cell)
                for (let k = 0; midX + k * cell - w / 2 < gridRight; k = k > 0 ? -k : -k + 1) {
                    const x = midX + k * cell - Math.floor(cols / 2) * cell
                    const r = Qt.rect(x, y, w, h)
                    if (x < gridLeft || x + w > gridRight || !free(r, uid)) continue
                    insert(uid, kind, r, front)
                    return
                }
        insert(uid, kind, Qt.rect(midX - Math.floor(cols / 2) * cell, midY - Math.floor(rows / 2) * cell, w, h), front)
    }
    function insert(uid, kind, r, front) {
        items.append(Object.assign({ uid: uid, kind: kind, behind: !front }, anchored(r)))
        selected = uid
        save()
    }
    function remove(index) { if (index < 0) return; items.remove(index); save() }

    // ---- the widget's own menu (outside the editor): there is no editor's Undo there, so a removal is offered back
    property string undoable: ""             // the layout as that removal left it; anything changed since is not undone by it
    function widgetMenu(uid, kind, at) {
        Popups.dismiss()
        const rows = [{ text: I18n.tr("Edit widgets"), icon: "edit-rename", run: () => { editing = true; selected = uid } }]
        if (hasOptions(kind)) rows.push({ text: I18n.tr("Widget settings"), icon: "document-properties", run: () => { editing = true; selected = uid; opened = uid } })
        rows.push({ sep: true }, { text: I18n.tr("Remove widget"), icon: "edit-delete", run: () => {
            remove(indexOf(uid))
            undoable = written
            notice.say(I18n.tr("Widget “{name}” removed", { name: nameOf(kind) }), I18n.tr("Undo"))
        } })
        menu.show(at.x, at.y, rows)
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: desk.height - desk.areaBottom + 40 }
        onActed: if (desk.written === desk.undoable) desk.undo()
    }

    // ---- the editor by keys, after a click or after it was entered: Tab takes the next widget, the arrows move it
    // by a cell, Enter goes into its settings. The keys of a field or a button that has the focus stay its own
    signal intoOptions(string uid)
    onOpenedChanged: if (!opened && editing) forceActiveFocus()
    Keys.onPressed: e => {
        if (!editing || dragging || hand || xray || !items.count) return
        const i = indexOf(selected)
        if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) {
            const to = i + (e.key === Qt.Key_Tab ? 1 : -1)
            if (i >= 0 && (to < 0 || to >= items.count)) { selected = ""; return }       // past the last: the focus goes on
            selected = items.get(i < 0 ? (e.key === Qt.Key_Tab ? 0 : items.count - 1) : to).uid
        } else if (i < 0) return
        else if (e.key === Qt.Key_Left || e.key === Qt.Key_Right || e.key === Qt.Key_Up || e.key === Qt.Key_Down) {
            const r = rectOf(items.get(i))
            const dx = e.key === Qt.Key_Left ? -cell : e.key === Qt.Key_Right ? cell : 0
            const dy = e.key === Qt.Key_Up ? -cell : e.key === Qt.Key_Down ? cell : 0
            aim(selected, Qt.rect(r.x + dx, r.y + dy, r.width, r.height), true)
            drop(i)
        } else if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && hasOptions(items.get(i).kind)) {
            opened = selected
            intoOptions(selected)
        } else return
        e.accepted = true
    }

    // ---- parallax: the picture leans away from the pointer, the widgets lean further, the nearer the more.
    // The pointer is known only over the bare desktop; anywhere else everything settles back.
    readonly property bool parallax: Config.get("desktop.parallax", false, screen)
    readonly property bool leaning: parallax && Anim.on          // no motion without animations
    // every widget with a shadow is drawn into a texture of its own and blurred again whenever it changes
    readonly property bool shadow: Config.get("desktop.widget_shadow", true, screen)
    readonly property real reach: ({ light: 8, medium: 16, strong: 28 })[Config.get("desktop.parallax_strength", "medium", screen)] || 16
    property real leanX: 0
    property real leanY: 0
    Behavior on leanX { NumberAnimation { duration: Anim.ms(450); easing.type: Easing.OutCubic } }
    Behavior on leanY { NumberAnimation { duration: Anim.ms(450); easing.type: Easing.OutCubic } }
    // the picture is drawn this much larger, so that no edge of it shows
    property real zoom: leaning && height > 0 ? 1 + 2 * reach / height : 1
    Behavior on zoom { NumberAnimation { duration: Anim.ms(350) } }
    function lean() {
        if (dragging) return                 // the widget in the hand must not slide from under it
        const on = leaning && !editing && pointer.hovered && width > 0 && height > 0
        leanX = on ? clamp(1 - 2 * pointer.point.position.x / width, -1, 1) : 0
        leanY = on ? clamp(1 - 2 * pointer.point.position.y / height, -1, 1) : 0
    }
    onLeaningChanged: lean()
    onDraggingChanged: lean()
    HoverHandler { id: pointer; onPointChanged: { desk.lean(); desk.sway() } onHoveredChanged: { desk.lean(); desk.sway() } }

    // ---- the menu of the empty desktop (in-window PopupMenu: exact cursor position, instant single-click reopen)
    MouseArea {
        anchors.fill: parent
        acceptedButtons: desk.editing ? Qt.LeftButton : Qt.RightButton
        enabled: !desk.dragging             // a menu opened now would take the pointer from the widget in the hand
        onPressed: m => {
            Popups.dismiss()
            if (desk.editing) { desk.selected = ""; desk.forceActiveFocus(); return }
            menu.show(m.x, m.y, [
                { text: I18n.tr("Edit widgets"), icon: "edit-rename", run: () => desk.editing = true },
                { sep: true },
                { text: I18n.tr("Wallpaper settings"), icon: "document-properties", run: () => Shell.openSettings("appearance") }
            ])
        }
    }
    function closeMenu() { Popups.dismiss(); menu.close() }
    PopupMenu {
        id: menu
        anchors.fill: parent
        z: 50
    }

    // ---- what the desktop shows, cut at its edge while it is drawn small. From the bottom: the widgets behind the subject,
    // the subject, the grid, the widgets in front. The handles of the widgets lie over all of it and are not cut
    Depth { id: net; screen: desk.screen; picture: desk.picture; wanted: desk.editing || desk.anyBehind }
    readonly property alias net: net
    Item {
        id: content
        anchors.fill: parent
        z: 1
        clip: desk.shrink > 0

        // the sheets of the X-ray
        Repeater {
            model: desk.apart > 0 ? [0.5, 0.9, 1.9, 3.9] : []
            Cut {
                required property int index
                required property real modelData
                readonly property bool aimed: desk.landing !== null && index === (desk.landing.layer === "behind" ? 1 : desk.landing.layer === "front" ? 3 : -1)
                anchors.fill: parent
                z: modelData
                opacity: desk.apart
                fill: index === 0 ? "transparent" : Qt.rgba(Theme.raised.r, Theme.raised.g, Theme.raised.b, aimed ? 0.6 : 0.3)
                line: aimed ? Theme.accent : Theme.faint
                size: 0; lineWidth: (aimed ? 5 : 2.5) * desk.px; antialiasing: true
                transform: Matrix4x4 { matrix: desk.sheetMatrix(index, 0, 0) }
            }
        }
        Item {
            id: backLayer; anchors.fill: parent; z: 1
            transform: [
                Translate { x: desk.leanX * desk.reach * 0.5; y: desk.leanY * desk.reach * 0.5 },
                Matrix4x4 { matrix: desk.sheetMatrix(1, 0, 0) }
            ]
        }
        Item {
            id: frontLayer; anchors.fill: parent; z: 4
            transform: [
                Translate { x: desk.leanX * desk.reach * 1.4; y: desk.leanY * desk.reach * 1.4 },
                Matrix4x4 { matrix: desk.sheetMatrix(3, 0, 0) }
            ]
        }
        Image {
            id: subject
            anchors.fill: parent
            z: 2
            source: net.shown
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            sourceSize: Qt.size(desk.width, desk.height)     // as the wallpaper's own, so that both crop alike
            opacity: net.shown.toString() && status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Anim.ms(350) } }
            transform: [
                Scale { origin.x: desk.width / 2; origin.y: desk.height / 2; xScale: desk.zoom; yScale: desk.zoom },
                Translate { x: desk.leanX * desk.reach; y: desk.leanY * desk.reach },
                Matrix4x4 { matrix: desk.sheetMatrix(2, 0, 0) }
            ]
            // lit up while the depth switch is pointed at
            layer.enabled: net.peek
            layer.effect: MultiEffect { colorization: 0.55; colorizationColor: Theme.accent }
        }

        // ---- the grid, only while something is being moved
        Item {
            anchors.fill: parent
            z: 3
            opacity: desk.dragging ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Rectangle { anchors.fill: parent; color: Theme.well; opacity: 0.22 }
            // lines from the middle to every edge of the screen; built only for the editor
            readonly property int firstX: Math.ceil(-desk.midX / desk.cell)
            readonly property int firstY: Math.ceil(-desk.midY / desk.cell)
            id: lines
            Repeater {
                model: desk.editing ? Math.floor((desk.width - desk.midX) / desk.cell) - lines.firstX + 1 : 0
                Rectangle {
                    required property int index
                    x: desk.midX + (lines.firstX + index) * desk.cell
                    width: desk.px; height: desk.height
                    color: "#ffffff"        // data: seen over any wallpaper
                    opacity: x === desk.midX ? 0.3 : 0.12
                }
            }
            Repeater {
                model: desk.editing ? Math.floor((desk.height - desk.midY) / desk.cell) - lines.firstY + 1 : 0
                Rectangle {
                    required property int index
                    y: desk.midY + (lines.firstY + index) * desk.cell
                    height: desk.px; width: desk.width
                    color: "#ffffff"        // data: seen over any wallpaper
                    opacity: y === desk.midY ? 0.3 : 0.12
                }
            }
            Repeater { model: desk.guidesX; Rectangle { required property var modelData; x: modelData; width: 2 * desk.px; height: desk.height; color: Theme.accent } }
            Repeater { model: desk.guidesY; Rectangle { required property var modelData; y: modelData; height: 2 * desk.px; width: desk.width; color: Theme.accent } }
        }
        // the shadow of the place
        Cut {
            z: 3.5
            lineWidth: 2 * desk.px
            visible: desk.dragging
            x: desk.target.x; y: desk.target.y; width: desk.target.width; height: desk.target.height
            fill: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16)
            line: Theme.accent
            Behavior on x { NumberAnimation { duration: Anim.ms(90) } }
            Behavior on y { NumberAnimation { duration: Anim.ms(90) } }
        }
    }

    // where the panel is on the real desktop: a widget may go under it
    Item {
        z: 3
        visible: desk.editing && opacity > 0
        opacity: desk.shrink * (1 - desk.apart)
        x: desk.panelPos === "right" ? desk.areaRight : 0; y: desk.panelPos === "bottom" ? desk.areaBottom : 0
        width: desk.panelPos === "left" || desk.panelPos === "right" ? desk.panelZone : desk.width
        height: desk.panelPos === "left" || desk.panelPos === "right" ? desk.height : desk.panelZone
        Rectangle { anchors.fill: parent; color: Theme.paper; opacity: 0.6; border.width: desk.px; border.color: Theme.faint }     // own: where the taskbar will be
        Text {
            anchors.centerIn: parent; rotation: parent.width < parent.height ? -90 : 0
            text: I18n.tr("Taskbar"); color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody * desk.px
        }
    }

    Repeater {
        model: items
        delegate: Item {
            id: w
            required property int index
            required property string uid
            required property string kind
            required property string ax
            required property string ay
            required property int cx
            required property int cy
            required property int cw
            required property int ch
            required property bool behind
            required property bool out
            readonly property rect home: desk.rectOf({ ax: ax, ay: ay, cx: cx, cy: cy, cw: cw, ch: ch, out: out })
            readonly property var info: desk.installed[kind]
            // the widget's own settings: what options.toml declares, over by what is set for this copy,
            // over by what the options window is trying right now (not stored)
            readonly property var optionList: info && info.options ? info.options : []
            readonly property var chosen: {
                const out = {}
                for (const o of optionList) out[o.key] = o.default
                return Object.assign(out, OptionSource.migrate(optionList, kept.options), optionsWindow.preview)
            }
            // what the widget is handed: a colour or font with `sources` as what it stands for now, so it follows the
            // theme and the wallpaper; a colour that may be half transparent is stored as #rrggbbaa, and QML reads
            // eight digits as #aarrggbb
            // a widget with `bare: true` writes straight on the wallpaper unless its own plate is on
            readonly property bool plateless: !!(body.item && body.item.bare) && chosen.plate !== true
            // null: its colour stays as it is (it has a plate, or a colour of its own was chosen)
            readonly property var ink: !plateless || (chosen.color && chosen.color !== "theme:ink-bright") ? null
                : desk.inkMode === "dark" || desk.inkMode === "auto" && desk.brightAt(home) ? desk.darkInk : desk.lightInk
            readonly property var cfg: {
                if (ink === null && !optionList.some(o => o.alpha || OptionSource.sourced(o))) return chosen
                const out = Object.assign({}, chosen)
                for (const o of optionList) {
                    if (o.kind === "font") out[o.key] = OptionSource.family(out[o.key], { ui: Theme.fontUi, mono: Theme.fontMono })
                    else if (OptionSource.sourced(o)) out[o.key] = OptionSource.resolve(out[o.key], desk.themeColors, OptionSource.sourceOf(out[o.key]) === "wallpaper" ? desk.palette : {})
                    else if (o.alpha) out[o.key] = ColorPick.qml(out[o.key] ?? "")
                }
                if (ink !== null) out.color = ink
                return out
            }
            // { key: "theme" | "wallpaper" | "own" }, for a widget that draws them differently
            readonly property var cfgSources: {
                const out = {}
                for (const o of optionList) if (OptionSource.sourced(o)) out[o.key] = OptionSource.sourceOf(chosen[o.key])
                return out
            }
            readonly property int minW: (body.item && body.item.minCols || 4) * desk.cell
            readonly property int minH: (body.item && body.item.minRows || 2) * desk.cell

            // `free`: the pointer decides the place; `held`: no easing meanwhile. Set in this order on release,
            // so that the way home is animated
            property bool free: false
            property bool held: false
            property real fx
            property real fy
            property real fw
            property real fh
            x: free ? fx : home.x; y: free ? fy : home.y
            width: free ? fw : home.width; height: free ? fh : home.height
            // later in the list is higher; in front of the subject is higher than behind it. Selecting must not
            // change this: the pointer has to take the widget that is seen on top, not the selected one under it
            z: held ? 6 : 4 + (behind ? 0 : 0.4) + index / 10000
            transform: [
                Translate { x: desk.leanX * desk.reach * (w.behind ? 0.5 : 1.4); y: desk.leanY * desk.reach * (w.behind ? 0.5 : 1.4) },
                Matrix4x4 { matrix: desk.sheetMatrix(w.behind ? 1 : 3, w.x, w.y) }
            ]
            scale: held ? 1.02 : 1
            Behavior on x { enabled: !w.held; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on y { enabled: !w.held; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on width { enabled: !w.held; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on height { enabled: !w.held; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on scale { NumberAnimation { duration: Anim.ms(120) } }

            readonly property bool picked: desk.editing && desk.selected === uid
            property rect start             // where it was when taken: the pointer's way is counted from here
            function grab() { desk.selected = uid; fx = x; fy = y; fw = width; fh = height; start = Qt.rect(fx, fy, fw, fh); held = true; free = true; desk.aim(uid, Qt.rect(fx, fy, fw, fh), true); desk.dragging = true }
            // let go over the panel of the editor: taken off the desktop
            function release() {
                if (!held) return
                held = false
                const gone = desk.landing !== null
                desk.landing = null
                if (gone) { desk.settle(); desk.remove(index); return }
                desk.drop(index); free = false
            }

            HoverHandler { id: hover }
            WidgetStore { id: kept; uid: w.uid }
            // the right button is the widget's menu; the other buttons and the wheel go through to the widget
            MouseArea {
                anchors.fill: parent
                enabled: !desk.editing
                acceptedButtons: Qt.RightButton
                onPressed: m => desk.widgetMenu(w.uid, w.kind, mapToItem(desk, m.x, m.y))
            }

            Loader {
                id: body
                // the picture of the widget lives in its layer; its handles stay on top of all
                parent: w.behind ? backLayer : frontLayer
                x: w.x; y: w.y
                z: w.held ? 100000 : w.index
                width: w.width; height: w.height
                scale: w.scale
                source: w.info ? w.info.url : ""
                onLoaded: {
                    w.supportsCovered = !!(item && "covered" in item)
                    if ("store" in item) { kept.read(); item.store = kept }
                }
                // readable over any picture
                // not while it is in the hand: it moves, grows and scales every frame, and the blur would be redone each time
                layer.enabled: desk.shadow && !w.held && !(body.item && body.item.noShadow)
                layer.effect: MultiEffect { shadowEnabled: true; shadowColor: w.ink !== null && Qt.colorEqual(w.ink, desk.darkInk) ? desk.lightInk : "#000000"; shadowOpacity: 0.55; shadowBlur: 0.7; shadowVerticalOffset: 2 }   // data: a shadow under the letters
            }
            // the wallpaper's colours are worked out only while somebody needs them: a widget with a `palette` property, a
            // colour taken from the wallpaper, the options window offering them (a count that stays too high only costs one more run)
            Binding { target: body.item; property: "palette"; value: desk.palette; when: body.item && "palette" in body.item; restoreMode: Binding.RestoreNone }
            readonly property bool wantsPalette: !!(body.item && "palette" in body.item) || plateless && desk.inkMode === "auto"
                || optionList.some(o => OptionSource.sourced(o) && (OptionSource.sourceOf(chosen[o.key]) === "wallpaper"
                    || (optionsWindow.visible && o.sources.includes("wallpaper"))))
            onWantsPaletteChanged: desk.paletteUsers += wantsPalette ? 1 : -1
            // a widget with a `covered` property is told when a window hides all of it, and can stop its work (the sound bar stops listening)
            property bool supportsCovered: false
            readonly property bool isCovered: {
                const s = desk.screen
                if (!s || !supportsCovered || width <= 0 || height <= 0) return false
                const l = s.x + x, t = s.y + y, r = l + width, b = t + height
                return Windows.taskbar.some(o => !o.minimized && o.output === s.name && o.w > 0
                    && o.x <= l + 1 && o.y <= t + 1 && o.x + o.w >= r - 1 && o.y + o.h >= b - 1)
            }
            Binding { target: body.item; property: "covered"; value: w.isCovered; when: body.item !== null && w.supportsCovered; restoreMode: Binding.RestoreNone }
            Binding { target: body.item; property: "cfgSources"; value: w.cfgSources; when: body.item && "cfgSources" in body.item; restoreMode: Binding.RestoreNone }
            Binding { target: body.item; property: "cfg"; value: w.cfg; when: body.item && "cfg" in body.item; restoreMode: Binding.RestoreNone }
            // a widget whose package is gone or does not load keeps its place and can be removed
            Surface {
                anchors.fill: parent
                visible: !w.info || body.status === Loader.Error
                Text { anchors.centerIn: parent; width: parent.width - 8; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                       text: I18n.tr("Widget “{name}” is not available", { name: w.kind }); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
            }

            // the corner resizes
            Cut {
                readonly property bool own: !!(body.item && body.item.freeResize)
                visible: desk.editing ? !desk.xray : own && (hover.hovered || w.held)
                // of a widget that hangs over the edge it stays on the screen, or the widget could not be made smaller again
                readonly property real over: desk.editing ? 8 * desk.px : -2
                x: Math.min(w.width, desk.editing ? desk.width - w.x : w.width) + over - width
                y: Math.min(w.height, desk.editing ? desk.height - w.y : w.height) + over - height
                z: 1
                width: desk.editing ? 18 * desk.px : 12; height: width; size: Theme.rTag * desk.px
                // own: outside the editor it is seen over any wallpaper and any widget
                fill: desk.editing ? Theme.accent : "#80000000"; line: desk.editing ? Theme.paper : "#ccffffff"; lineWidth: 2 * desk.px   // data: black and white, seen anywhere
                MouseArea {
                    anchors.fill: parent; anchors.margins: -3
                    cursorShape: Qt.SizeFDiagCursor
                    preventStealing: true
                    acceptedButtons: w.held ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
                    property point from
                    onPressed: m => { if (m.button !== Qt.LeftButton) return; desk.closeMenu(); from = mapToItem(desk, m.x, m.y); w.grab() }
                    onPositionChanged: m => {
                        if (!w.held) return
                        const p = mapToItem(desk, m.x, m.y)
                        w.fw = desk.clamp(w.start.width + p.x - from.x, w.minW, desk.width)
                        w.fh = desk.clamp(w.start.height + p.y - from.y, w.minH, desk.height)
                        desk.aim(w.uid, Qt.rect(w.fx, w.fy, w.fw, w.fh), !(m.modifiers & Qt.AltModifier))
                    }
                    onReleased: m => { if (m.button === Qt.LeftButton) w.release() }
                    onCanceled: w.release()
                }
            }

            // ---- editing
            Item {
                anchors.fill: parent
                visible: desk.editing
                // dark under light: seen over any wallpaper
                // cut at the edge of the small desktop, not seen between the panels
                Item {
                    readonly property real rim: 6 * desk.px
                    x: Math.max(0, -w.x) - rim; y: Math.max(0, -w.y) - rim
                    width: Math.min(w.width, desk.width - w.x) + rim - x
                    height: Math.min(w.height, desk.height - w.y) + rim - y
                    clip: w.x < 0 || w.y < 0 || w.x + w.width > desk.width || w.y + w.height > desk.height
                    Item {
                        id: lines
                        x: -parent.x; y: -parent.y; width: w.width; height: w.height
                        Cut { anchors.fill: lines; anchors.margins: -desk.px; fill: "transparent"; line: Theme.paper; lineWidth: (w.picked ? 4 : 3) * desk.px; opacity: 0.55 }
                        Cut { anchors.fill: lines; fill: "transparent"; line: Theme.accent; lineWidth: (w.picked ? 2 : 1) * desk.px }
                        Corners { shown: w.picked; color: Theme.accent; gap: 4 * desk.px; arm: 9 * desk.px; thick: 2 * desk.px }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    acceptedButtons: pressed ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
                    property point from
                    property bool carried: false    // on the X-ray it changes its layer, not its place
                    onPressed: m => {
                        if (m.button !== Qt.LeftButton) return
                        desk.forceActiveFocus()
                        desk.selected = w.uid
                        if (desk.xray) { carried = true; from = mapToItem(null, m.x, m.y); return }
                        from = mapToItem(desk, m.x, m.y); w.grab()
                    }
                    onPositionChanged: m => {
                        const at = mapToItem(null, m.x, m.y)
                        if (carried) {
                            if (desk.hand || Math.hypot(at.x - from.x, at.y - from.y) > 6) desk.carry({ uid: w.uid, kind: w.kind }, at)
                            return
                        }
                        if (!w.held) return
                        const p = mapToItem(desk, m.x, m.y)
                        w.fx = w.start.x + p.x - from.x; w.fy = w.start.y + p.y - from.y
                        desk.aim(w.uid, Qt.rect(w.fx, w.fy, w.fw, w.fh), !(m.modifiers & Qt.AltModifier))
                        const to = desk.overlay ? desk.overlay.landingAt(at, true) : null
                        desk.landing = to && to.layer === "remove" ? to : null
                    }
                    onReleased: m => { if (m.button !== Qt.LeftButton) return; if (carried) { carried = false; desk.letGo() } else w.release() }
                    onCanceled: { if (carried) { carried = false; desk.landing = null; desk.letGo() } else { desk.landing = null; w.release() } }
                }
            }

            Surface {
                material: "menu"
                id: bar
                parent: desk.overlay || desk        // at full size, over every widget
                z: 5
                visible: desk.editing && desk.shrink === 1 && !desk.xray && !w.held && !desk.dragging && (w.picked || hover.hovered || barHover.hovered)
                // over the top edge; inside the widget when there is no room above it. Always within the small desktop
                readonly property point corner: desk.toWindow(w.x, w.y)
                x: Math.round(desk.clamp(corner.x + (w.width * desk.viewK - width) / 2, desk.viewX, desk.viewX + desk.width * desk.viewK - width))
                y: Math.round(desk.clamp(corner.y - height + 8 < desk.viewY ? corner.y + 8 : corner.y - height + 8, desk.viewY, desk.viewY + desk.height * desk.viewK - height))
                width: buttons.width + 8; height: buttons.height + 8
                HoverHandler { id: barHover }
                MouseArea { anchors.fill: parent }
                Row {
                    id: buttons
                    anchors.centerIn: parent
                    spacing: 4
                    GlyphButton { icon: "go-up-symbolic"; tip: I18n.tr("Raise above"); enabled: items.count > 1 && desk.neighbour(w.index, 1) >= 0; onClicked: desk.restack(w.index, 1) }
                    GlyphButton { icon: "go-down-symbolic"; tip: I18n.tr("Put under"); enabled: items.count > 1 && desk.neighbour(w.index, -1) >= 0; onClicked: desk.restack(w.index, -1) }
                    TextButton {
                        visible: net.on && net.installed
                        text: w.behind ? I18n.tr("Behind subject") : I18n.tr("In front of subject")
                        onClicked: { items.setProperty(w.index, "behind", !w.behind); desk.save() }
                    }
                    TextButton {
                        visible: w.optionList.length > 0
                        text: I18n.tr("Settings")
                        chosen: desk.opened === w.uid
                        onClicked: { desk.selected = w.uid; desk.opened = desk.opened === w.uid ? "" : w.uid }
                    }
                    GlyphButton { icon: "window-close-symbolic"; tip: I18n.tr("Remove widget"); shortcut: "Delete"; onClicked: desk.remove(w.index) }
                }
            }
            // the widget's options, in the panel of the editor
            WidgetOptions {
                id: optionsWindow
                readonly property Item slot: desk.overlay ? desk.overlay.optionsSlot : null
                parent: slot || desk
                width: slot ? slot.width : 0
                visible: desk.editing && slot !== null && desk.opened === w.uid
                options: w.optionList
                values: w.chosen
                themeColors: desk.themeColors
                wallpaperColors: desk.palette
                maxHeight: slot ? slot.height : 0
                // a widget with `function action(key)` (or a signal) hears its buttons
                onActed: key => { if (body.item && "action" in body.item) body.item.action(key) }
                onChanged: (key, value) => kept.putOptions(OptionSource.write(w.optionList, kept.options, key, value))
                Connections {
                    target: desk
                    // once the rows are shown: to the first of them
                    function onIntoOptions(uid) { if (uid === w.uid) Qt.callLater(() => { const first = optionsWindow.nextItemInFocusChain(true); if (first) first.forceActiveFocus(Qt.TabFocusReason) }) }
                }
            }
        }
    }

    // ---- the windows of this monitor get out of the way of the editor, and come back after it
    property var parted: []
    function part(on) {
        if (on) parted = Windows.taskbar.filter(o => !o.minimized && screen && o.output === screen.name).map(o => o.id)
        for (const id of parted) if (on) Windows.minimize(id); else Windows.restore(id)
        if (!on) parted = []
    }
    Component.onDestruction: if (parted.length) part(false)
    // the keys go to the editor, not to a note that was being written
    onEditingChanged: {
        lean()
        closeMenu()
        part(editing)
        if (editing) { forceActiveFocus(); net.refresh() } else { selected = ""; opened = ""; xray = false; hand = null; landing = null; settle() }
    }
}
