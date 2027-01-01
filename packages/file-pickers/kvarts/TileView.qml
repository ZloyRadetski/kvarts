import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Tiles: folders as folders, pictures in rows of one height with their own proportions, texts as sheets of paper.
FileScroll {
    id: root
    signal menuRequested(var rows, real gx, real gy)
    signal sortRequested(real gx, real gy)

    readonly property real size: (picker.thumbSize === "small" ? 0.72 : picker.thumbSize === "large" ? 1.4 : 1) * (picker.zoom || 1)
    readonly property real pad: width < 520 ? 8 : Theme.s4 - 8    // the tiles have 8 of their own
    readonly property real base: Math.round(142 * size)          // own: the height of a picture before its row is stretched

    function aspect(e) {
        if (e.is_dir) return 200 / 124
        if (e.kind !== "image" && e.kind !== "video") return 120 / 156
        const p = picker.peekOf(e.path)
        return p && p.width > 0 && p.height > 0 ? Math.max(0.56, Math.min(2.4, p.width / p.height)) : e.kind === "video" ? 16 / 9 : 4 / 3
    }

    build: () => {
        const list = picker.entries, room = width - 2 * pad - 4, gap = Theme.s1
        const out = []
        let y = 0
        const put = r => { r.y = y; y += r.h; out.push(r) }
        put({ kind: "head", h: headProbe.heightFor(width - 2 * (pad + 8), picker) })
        // folders first, or everything mixed when they are not sorted apart
        let dirs = 0
        while (dirs < list.length && list[dirs].is_dir) dirs++
        const apart = !list.slice(dirs).some(e => e.is_dir)
        if (!apart) dirs = 0
        if (dirs > 0) {
            put({ kind: "section", title: I18n.tr("Folders"), note: String(dirs), sorts: dirs === list.length, h: 46 })
            const n = Math.max(1, Math.floor((room + gap) / (Math.max(96, 126 * size) + gap)))
            const w = Math.min(240 * Math.max(1, size), (room - gap * (n - 1)) / n)
            const art = Math.round((w - 20) * 124 / 200)
            for (let i = 0; i < dirs; i += n) {
                const cells = []
                for (let k = i; k < Math.min(dirs, i + n); k++) cells.push({ i: k, e: list[k], x: pad + (k - i) * (w + gap), w: w })
                put({ kind: "cells", h: art + 20 + 7 + 34 + gap, art: art, edge: 10, cells: cells })
            }
        }
        if (list.length > dirs) {
            put({ kind: "section", title: picker.kindFilter ? say.kinds(picker.kindFilter) : apart ? I18n.tr("Files") : I18n.tr("Everything"),
                  note: String(list.length - dirs), sorts: true, h: 46 })
            let row = [], sum = 0
            const flush = full => {
                // the row is stretched to the edge, but not without end
                const free = room - gap * (row.length - 1) - 16 * row.length
                const art = Math.round(full ? Math.min(base * 1.6, free / sum) : Math.min(base, free / sum))
                let x = pad
                const cells = row.map(it => {
                    const w = it.a * art + 16
                    const c = { i: it.i, e: it.e, x: x, w: w }
                    x += w + gap
                    return c
                })
                put({ kind: "cells", h: art + 16 + 7 + 32 + gap, art: art, edge: 8, cells: cells })
                row = []; sum = 0
            }
            for (let i = dirs; i < list.length; i++) {
                const a = aspect(list[i])
                // one more would press the row below its height: does it end closer to it with or without it?
                if (row.length > 0) {
                    const now = (room - gap * (row.length - 1) - 16 * row.length) / sum
                    const more = (room - gap * row.length - 16 * (row.length + 1)) / (sum + a)
                    if (more < base && now - base <= base - more || more < base * 0.8) flush(true)
                }
                row.push({ i: i, e: list[i], a: a })
                sum += a
            }
            if (row.length) flush((room - gap * (row.length - 1) - 16 * row.length) / sum <= base * 1.15)
        }
        return { rows: out, tall: y + Theme.s4 }
    }
    // the picture and the name are the file; the strips beside them are a place for a frame to begin
    gripAt: (c, x, y) => x > 8 && x < c.w - 8 && y > 6
    PageHead { id: headProbe; visible: false; picker: root.picker; say: root.say }

    line: Item {
        id: line
        readonly property var row: parent ? parent.row : null
        readonly property string kind: row ? row.kind : ""
        // made once and kept: a line is used for other rows while one scrolls
        Loader {
            x: root.pad + 8; width: root.width - 2 * x
            active: line.kind === "head"
            sourceComponent: PageHead { picker: root.picker; say: root.say }
        }
        Loader {
            x: root.pad + 8; width: root.width - 2 * x
            y: 14
            active: line.kind === "section"
            sourceComponent: SectionHead {
                id: head
                title: line.row && line.row.title || ""
                note: line.row && !line.row.sorts && line.row.note || ""
                action: line.row && line.row.sorts ? root.say.sorted(root.picker.sort) + (root.picker.sortDesc ? " ↓" : " ↑") : ""
                Accessible.role: Accessible.Button
                Accessible.name: action
                onActed: { const p = head.mapToItem(root, head.width, head.height); root.sortRequested(p.x, p.y) }
            }
        }
        // the tiles stay when a line gets fewer: made anew at every width, they made the window follow the hand in jumps
        Repeater {
            model: Slots { wanted: line.kind === "cells" ? line.row.cells.length : 0 }
            Surface {
                id: tile
                required property int index
                readonly property var cell: line.row && line.row.cells ? line.row.cells[index] || null : null
                // taken over only when it is another file: rows are laid anew at every width, and the name, the picture
                // and the marks have no reason to be worked out again
                property var e: null
                function take() { const now = cell ? cell.e : null; if (now !== e) e = now }
                onCellChanged: take()
                Component.onCompleted: take()
                readonly property real edge: line.row && line.row.edge || 8
                readonly property real art: line.row && line.row.art || 0
                readonly property bool selected: !!e && root.picker.selRev >= 0 && root.picker.isSelected(e.path)
                readonly property bool target: !!cell && root.dropAt === cell.i
                readonly property bool lit: !!cell && root.hovered === cell.i
                readonly property var known: e && root.picker.peekRev >= 0 ? root.picker.peekOf(e.path) : null
                visible: !!cell
                x: cell ? cell.x : 0
                width: cell ? cell.w : 0; height: line.row ? line.row.h - Theme.s1 : 0
                radius: Theme.radius * Style.tile.radius
                opacity: e && root.picker.isManager && root.picker.isCut(e.path) ? 0.5 : 1
                color: selected || target ? Style.tile.on.fill : lit ? Theme.button : "transparent"
                border.width: selected || target ? Style.tile.on.line_width : 0
                border.color: Style.tile.on.line
                Accessible.role: Accessible.ListItem
                Accessible.name: e ? e.name + ", " + root.say.kind(e) : ""
                Accessible.selectable: true
                Accessible.selected: selected
                Accessible.onPressAction: if (cell) root.choose(cell.i, false)

                FileArt {
                    id: art
                    x: tile.edge; y: tile.edge
                    width: tile.width - 2 * tile.edge; height: tile.art
                    picker: root.picker
                    entry: tile.e
                    tint: tile.e && tile.e.is_dir && tags.first ? tags.first.color : "transparent"
                    lit: tile.lit || tile.selected || tile.target
                    back: tile.selected || tile.target ? Theme.raised : tile.lit ? Theme.button : Theme.paper
                }
                Cut {      // how long a video is
                    visible: lasts.text !== ""
                    anchors { right: art.right; bottom: art.bottom; margins: 7 }
                    width: lasts.implicitWidth + 10; height: 18
                    size: Theme.rTag; fill: Theme.sheet
                    Text {
                        id: lasts
                        anchors.centerIn: parent
                        text: tile.known ? root.say.duration(tile.known.duration_ms) : ""
                        color: Theme.inkBright
                        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                    }
                }
                Cut {      // the mark of a chosen one has a place of its own: the name does not move
                    visible: tile.selected
                    anchors { left: art.left; top: art.top; margins: 6 }
                    width: 20; height: 20
                    size: Theme.rTag; fill: Theme.accent
                    Icon { anchors.centerIn: parent; name: "object-select"; size: 13; color: Theme.paper }
                }
                Text {
                    id: name
                    visible: !edit.active
                    anchors { left: art.left; right: tags.first ? tags.left : art.right; rightMargin: tags.first ? 6 : 0; top: art.bottom; topMargin: 7 }
                    text: tile.e ? tile.e.name : ""
                    elide: Text.ElideMiddle
                    color: Theme.inkBright
                    font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                TagDots { id: tags; visible: !edit.active; anchors { right: art.right; verticalCenter: name.verticalCenter } say: root.say; entry: tile.e }
                Tip { item: tile; text: name.truncated ? name.text : ""; hovered: tile.lit; delay: 700 }
                Text {
                    anchors { left: art.left; right: art.right; top: name.bottom; topMargin: 1 }
                    visible: !edit.active
                    elide: Text.ElideRight
                    text: {
                        if (!tile.e) return ""
                        if (tile.e.is_dir) return tile.known ? root.say.items(tile.known.count || 0) : ""
                        const px = tile.known && tile.known.width > 0 && tile.width > 180 ? " · " + tile.known.width + "×" + tile.known.height : ""
                        return root.say.size(tile.e.size) + px
                    }
                    color: Theme.dim
                    font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                }
                Loader {
                    id: edit
                    active: !!tile.e && root.picker.renamingPath === tile.e.path
                    anchors { left: art.left; right: art.right; top: art.bottom; topMargin: 5 }
                    sourceComponent: NameEdit { picker: root.picker; entry: tile.e }
                }
            }
        }
    }
}
