import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The list: one line for a file, headings by time when it is sorted by date, and a ruler of the sizes when it is sorted by
// size. Which columns there are and how wide they are is kept for all folders (FileMemory "columns").
FileScroll {
    id: root
    signal menuRequested(var rows, real gx, real gy)

    readonly property bool narrow: width < 600
    readonly property real pad: narrow ? 8 : Theme.s4 - 10
    readonly property int rowTall: Math.max(26, Math.round(34 * Math.min(1.6, picker.zoom || 1)))
    readonly property real nameX: 68                      // the check mark and the picture come before it
    property real most: 1                                 // the largest file, a full ruler
    property real headAt: 0
    inset: scroll >= headAt ? 32 : 0

    // ---- the columns
    readonly property var kept: FileMemory.get("columns", {})
    property var widths: kept.widths || {}
    onKeptChanged: widths = kept.widths || {}
    readonly property bool farSearch: picker.isList || (picker.searching && picker.scope !== "here")
    readonly property bool ruled: picker.sort === "size" && !narrow && width > 760
    readonly property var all: [
        { id: "place", title: I18n.tr("Where"), width: 200, min: 80, max: 600, shown: false },
        { id: "tags", title: I18n.tr("Tags"), width: 72, min: 40, max: 160, shown: false },
        { id: "size", title: I18n.tr("Size"), width: 76, min: 64, max: 200, far: true, shown: true },
        { id: "kind", title: I18n.tr("Type"), width: 104, min: 60, max: 240, shown: true },
        { id: "mtime", title: I18n.trc("file column", "Modified"), width: 128, min: 84, max: 240, shown: true }
    ]
    function wanted(c) {
        const said = (kept.shown || {})[c.id]
        return c.id === "place" && farSearch ? true : said === undefined ? c.shown : said
    }
    // the name keeps room to be read: when there is too little, the type and the tags step aside, and the folder gets narrower
    function fitted(list) {
        const least = 200, room = width - 2 * pad - nameX - least
        const need = l => l.reduce((sum, c) => sum + c.width + 10, 0)
        for (const id of ["kind", "tags"]) if (need(list) > room) list = list.filter(c => c.id !== id)
        const over = need(list) - room
        if (over > 0) list = list.map(c => c.id === "place" ? Object.assign({}, c, { width: Math.max(c.min, c.width - over) }) : c)
        return need(list) > room && !narrow ? list.filter(c => c.id !== "mtime") : list
    }
    readonly property var columns: [{ id: "name", title: I18n.tr("Name") }].concat(fitted(all
        .filter(c => narrow ? c.id === "size" || c.id === "mtime" : wanted(c))
        .map(c => {
            const w = narrow ? (c.id === "size" ? 68 : 96) : (widths[c.id] || c.width) + (c.id === "size" && ruled ? 88 : 0)
            return Object.assign({}, c, { width: w })
        })))
    readonly property var places: heads.places
    function at(id) { return places[id] || { x: 0, width: 0 } }

    function saveColumns(change) { FileMemory.set("columns", Object.assign({}, kept, { widths: widths }, change)) }
    function columnRows() {
        return all.map(c => ({ text: c.title, checkable: true, checked: wanted(c),
                               run: () => { const s = Object.assign({}, kept.shown); s[c.id] = !wanted(c); saveColumns({ shown: s }) } }))
            .concat([{ sep: true }, { text: I18n.tr("Columns as they were"), run: () => FileMemory.set("columns", null) }])
    }

    FontMetrics { id: fm; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    // in a narrow pane there is no column for it: a file found further down says its folder in its name
    function nameOf(e) {
        return narrow && farSearch && !picker.isList && e.path.startsWith(picker.dir + "/") ? e.path.slice(picker.dir.length + 1) : e.name
    }
    function whereOf(e) {
        const d = e.path.slice(0, Math.max(1, e.path.lastIndexOf("/")))
        const home = picker.homeDir || ""
        if (!picker.isList && d === picker.dir) return ""
        if (!picker.isList && picker.dir !== "/" && d.startsWith(picker.dir + "/")) return d.slice(picker.dir.length + 1)
        return home !== "" && (d === home || d.startsWith(home + "/")) ? "~" + d.slice(home.length) : d
    }
    gripAt: (c, x, y) => x >= 28 && x <= nameX + Math.min(at("name").width, fm.advanceWidth(nameOf(c.e)) + 8)

    build: () => {
        const list = picker.entries, out = []
        let y = 0, max = 1, era = "", prev = null
        const put = r => { r.y = y; y += r.h; out.push(r); return r }
        put({ kind: "head", h: headProbe.heightFor(width - 2 * (pad + 10), picker) })
        headAt = y
        put({ kind: "titles", h: 32 + Theme.s1 })
        for (let i = 0; i < list.length; i++) {
            const e = list[i]
            if (!e.is_dir) max = Math.max(max, e.size)
            if (picker.sort === "mtime" && !e.is_dir) {
                const now = say.era(e.mtime)
                if (now !== era) { put({ kind: "era", title: now, h: 34 }); prev = null }
                era = now
            }
            // `up`, `down`: the paths of the lines it touches, to put one frame around neighbours that are chosen
            const r = put({ kind: "cells", h: rowTall, up: prev ? prev.cells[0].e.path : "", down: "", cells: [{ i: i, e: e, x: pad, w: width - 2 * pad }] })
            if (prev) prev.down = e.path
            prev = r
        }
        most = max
        return { rows: out, tall: y + Theme.s4 }
    }
    PageHead { id: headProbe; visible: false; picker: root.picker; say: root.say }

    function sortBy(field) {
        if (field === "place" || field === "tags") return
        picker.setSort(field, picker.sort === field ? !picker.sortDesc : field === "mtime" || field === "size")
    }

    component Data: Text {
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        elide: Text.ElideRight
        color: Theme.dim
        font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }

    line: Item {
        id: line
        readonly property var row: parent ? parent.row : null
        readonly property string kind: row ? row.kind : ""
        // taken over only when it is another file: rows are laid anew at every width (see TileView)
        property var e: null
        function take() { const now = row && row.cells ? row.cells[0].e : null; if (now !== e) e = now }
        onRowChanged: take()
        Component.onCompleted: take()
        readonly property int i: row && row.cells ? row.cells[0].i : -1

        Loader {
            x: root.pad + 10; width: root.width - 2 * x
            active: line.kind === "head"
            sourceComponent: PageHead { picker: root.picker; say: root.say }
        }
        Text {
            visible: line.kind === "era"
            x: root.pad + 10; y: 13
            text: line.row && line.row.title || ""
            color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Item {
            id: r
            readonly property bool selected: !!line.e && root.picker.selRev >= 0 && root.picker.isSelected(line.e.path)
            readonly property bool above: selected && line.row.up !== "" && root.picker.isSelected(line.row.up)
            readonly property bool below: selected && line.row.down !== "" && root.picker.isSelected(line.row.down)
            readonly property bool target: line.i >= 0 && root.dropAt === line.i
            readonly property bool lit: line.i >= 0 && root.hovered === line.i
            readonly property var known: line.e && root.picker.peekRev >= 0 ? root.picker.peekOf(line.e.path) : null
            visible: line.kind === "cells"
            x: root.pad; width: root.width - 2 * x; height: root.rowTall
            opacity: line.e && root.picker.isManager && root.picker.isCut(line.e.path) ? 0.5 : 1
            clip: above || below
            Accessible.role: Accessible.ListItem
            Accessible.name: line.e ? [line.e.name, root.say.kind(line.e), line.e.is_dir ? "" : root.say.size(line.e.size), root.say.date(line.e.mtime)].filter(t => t).join(", ") : ""
            Accessible.selectable: true
            Accessible.selected: selected
            Accessible.onPressAction: root.choose(line.i, false)

            Surface {      // neighbours that are chosen share one frame: its corners lie outside of the lines between
                y: r.above ? -20 : 0
                width: parent.width; height: parent.height + (r.above ? 20 : 0) + (r.below ? 20 : 0)
                radius: Theme.radius * Style.row.radius
                color: r.selected || r.target ? Style.row.on.fill : r.lit ? Theme.button : "transparent"
                border.width: r.selected || r.target ? Style.tile.on.line_width : 0
                border.color: Style.tile.on.line
            }

            Icon {
                visible: r.selected
                x: 10; anchors.verticalCenter: parent.verticalCenter
                name: "object-select"; size: 13; color: Theme.inkBright
            }
            Item {
                id: pic
                x: 30; anchors.verticalCenter: parent.verticalCenter
                width: 28; height: 20
                Loader {
                    anchors.fill: parent
                    readonly property bool pictured: !!line.e && (line.e.kind === "image" || line.e.kind === "video")
                    sourceComponent: !line.e ? null : pictured ? thumb : glyph
                    Component { id: thumb; FileArt { picker: root.picker; entry: line.e; back: r.selected || r.target ? Theme.raised : r.lit ? Theme.button : Theme.paper } }
                    Component { id: glyph; Item { Icon { anchors.centerIn: parent; name: line.e ? root.say.glyph(line.e) : ""; size: 18
                        color: line.e && line.e.is_dir && tags.first ? tags.first.color : r.selected || r.lit ? Theme.inkBright : Theme.ink } } }
                }
            }
            Text {
                id: name
                visible: !edit.active
                x: root.nameX; anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, root.at("name").width - (tags.visible && tags.first ? tags.width + 10 : 0))
                text: line.e ? root.nameOf(line.e) : ""
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: Theme.inkBright
                font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            TagDots {
                id: tags
                readonly property bool column: root.places.tags !== undefined
                visible: !edit.active
                x: column ? root.nameX + root.at("tags").x : name.x + name.width + 8
                anchors.verticalCenter: parent.verticalCenter
                say: root.say; entry: line.e
            }
            Tip { item: r; text: name.truncated ? name.text : ""; hovered: r.lit; delay: 700 }
            Loader {
                id: edit
                active: !!line.e && root.picker.renamingPath === line.e.path
                x: root.nameX - 7; width: root.at("name").width; anchors.verticalCenter: parent.verticalCenter
                sourceComponent: NameEdit { picker: root.picker; entry: line.e }
            }
            Data {
                visible: root.places.place !== undefined
                x: root.nameX + root.at("place").x; width: root.at("place").width
                text: line.e && visible ? root.whereOf(line.e) : ""; elide: Text.ElideMiddle
            }
            Data {
                visible: root.places.size !== undefined
                x: root.nameX + root.at("size").x + (root.ruled ? 88 : 0); width: root.at("size").width - (root.ruled ? 88 : 0)
                horizontalAlignment: Text.AlignRight
                text: !line.e ? "" : line.e.is_dir ? (r.known ? root.say.items(r.known.count || 0) : "") : root.say.size(line.e.size)
                color: Theme.ink
            }
            TickRuler {
                visible: root.ruled && !!line.e && !line.e.is_dir
                x: root.nameX + root.at("size").x; width: 80; anchors.verticalCenter: parent.verticalCenter
                height: 6; tick: 6; gap: 4; major: 0; marked: false
                color: r.selected ? Theme.inkBright : Theme.dim; track: "transparent"
                value: line.e && !line.e.is_dir ? Math.max(0.03, line.e.size / root.most) : 0
            }
            Data {
                visible: root.places.kind !== undefined
                x: root.nameX + root.at("kind").x; width: root.at("kind").width
                text: line.e ? root.say.kind(line.e) : ""
            }
            Data {
                visible: root.places.mtime !== undefined
                x: root.nameX + root.at("mtime").x; width: root.at("mtime").width
                text: line.e ? root.say.date(line.e.mtime) : ""
            }
        }
    }

    // the titles of the columns: they stay when the page goes under them
    Rectangle {
        z: 5
        x: 0; y: Math.max(0, root.headAt - root.scroll)
        width: root.width - 10; height: 32
        color: Theme.paper
        TableHead {
            id: heads
            x: root.pad + root.nameX; width: root.width - 2 * root.pad - root.nameX - 10
            columns: root.columns
            sort: root.picker.sort; descending: root.picker.sortDesc
            onSorted: id => root.sortBy(id)
            onResized: (id, w) => {
                const next = Object.assign({}, root.widths)
                next[id] = Math.round(w - (id === "size" && root.ruled ? 88 : 0))
                root.widths = next
            }
            onSettled: root.saveColumns({})
            onMenuRequested: (x, y) => root.menuRequested(root.columnRows(), heads.mapToItem(root, x, y).x, heads.mapToItem(root, x, y).y)
        }
        Rectangle { x: root.pad; width: root.width - 2 * x; height: 1; anchors.bottom: parent.bottom; color: Theme.line }
    }
}
