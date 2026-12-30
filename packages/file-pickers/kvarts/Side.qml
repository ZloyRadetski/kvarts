import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Where one can go: places, pinned folders (both can be put in another order by hand), kept searches, tags, disks with
// their room, the shelf while it holds something. A section folds by a press on its name; the right edge makes the panel
// wider. Both are remembered (FileMemory "side").
// Beside two folders there is one list, and it acts on the folder that has the keys (picker.sideTarget).
// Keys: Tab to the panel, Up and Down along it, Enter goes there, Left and Right fold a section, Menu opens the menu.
FocusScope {
    id: root
    required property var picker
    required property Words say
    readonly property var to: picker.sideTarget || picker
    signal placeContextRequested(var place, real gx, real gy)
    signal searchContextRequested(var search, real gx, real gy)
    signal leave()                     // the keys go to the files
    activeFocusOnTab: true
    Accessible.role: Accessible.List
    Accessible.name: I18n.trc("file manager", "Places")

    readonly property var kept: FileMemory.get("side", {})
    function folded(id) { const f = (kept.folded || {})[id]; return f === undefined ? id === "tags" : f }
    function fold(id, on) { const f = Object.assign({}, kept.folded); f[id] = on; FileMemory.set("side", Object.assign({}, kept, { folded: f })) }

    readonly property var all: (picker.places || []).filter(p => p.group !== "mount" && (p.group !== "trash" || picker.isManager))
    readonly property var recents: Config.get("file_picker.recent", true) !== false ? [{ name: I18n.tr("Recents"), path: "recent:", icon: "clock", group: "recent" }] : []
    readonly property var groups: [
        { id: "places", name: I18n.trc("file manager", "Places"), list: recents.concat(all.filter(p => p.group !== "bookmark")) },
        { id: "pinned", name: I18n.tr("Pinned"), list: all.filter(p => p.group === "bookmark") },
        { id: "searches", name: I18n.tr("Searches"), list: FileMemory.get("searches", []).map((s, i) => ({ name: s.name, path: "search:" + i, icon: "find", group: "search", search: s })) },
        { id: "tags", name: I18n.tr("Tags"), list: say.tags.map(t => ({ name: t.text, path: "tag:" + t.id, group: "tag", color: t.color })) },
        { id: "disks", name: I18n.trc("file manager", "Disks"), list: (picker.places || []).filter(p => p.group === "mount") }
    ].filter(g => g.list.length > 0)
    // the place the open folder is in: the one with the longest path above it
    readonly property string under: {
        let best = ""
        if (picker.isTrash || to.isList) return ""
        for (const p of picker.places || []) {
            if (p.path && p.group !== "trash" && (to.dir === p.path || to.dir.startsWith(p.path === "/" ? "/" : p.path + "/")) && p.path.length > best.length) best = p.path
        }
        return best
    }
    function icon(p) {
        const has = p.icon || ""
        if (p.group === "trash") return "user-trash"
        if (p.group === "mount") return p.removable ? "drive-removable-media" : /remote/.test(has) ? "folder-remote" : "drive-harddisk"
        return ["user-home", "user-desktop", "folder-download", "folder-documents", "folder-pictures", "folder-videos", "folder-music", "folder-remote", "clock", "find"].indexOf(has) >= 0 ? has : "folder"
    }

    property string dragPath: ""
    property int dragTo: -1

    // how much is in the trash: asked for at the start and when something went away from the open folder
    property int trashed: -1
    readonly property string trashPath: { const t = all.find(p => p.group === "trash"); return t ? t.path : "" }
    onTrashPathChanged: askTrash.restart()
    property int seen: 0
    Timer { id: askTrash; interval: 800; onTriggered: if (root.trashPath !== "" && root.visible) root.picker.listBeside(root.trashPath) }
    Connections {
        target: root.to
        function onEntriesChanged() {
            const n = root.to.entries.length
            if (n < root.seen) askTrash.restart()
            root.seen = n
        }
    }
    Connections {
        target: root.picker
        function onBesideListed(dir, entries) { if (dir === root.trashPath) root.trashed = entries.length }
    }

    // ---- keys: `cursor` is "head:<section>" or the path of a place
    property string cursor: ""
    readonly property var line: {
        const out = []
        for (const g of groups) {
            out.push({ key: "head:" + g.id, section: g.id })
            if (!folded(g.id)) for (const p of g.list) out.push({ key: keyOf(p), section: g.id, place: p })
        }
        return out
    }
    function keyOf(p) { return p.path || p.device || p.name }
    onActiveFocusChanged: if (activeFocus && !line.some(l => l.key === cursor)) cursor = to.dir && line.some(l => l.key === to.dir) ? to.dir : line.length ? line[0].key : ""
    Keys.onPressed: e => {
        const at = line.findIndex(l => l.key === cursor), now = line[at]
        const menu = e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier))
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier)) return
        if (e.key === Qt.Key_Down) cursor = line[Math.min(line.length - 1, at + 1)].key
        else if (e.key === Qt.Key_Up) cursor = line[Math.max(0, at - 1)].key
        else if (e.key === Qt.Key_Home) cursor = line[0].key
        else if (e.key === Qt.Key_End) cursor = line[line.length - 1].key
        else if (now && (e.key === Qt.Key_Left || e.key === Qt.Key_Right)) {
            fold(now.section, e.key === Qt.Key_Left)
            if (e.key === Qt.Key_Left) cursor = "head:" + now.section
        } else if (now && (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space)) {
            if (now.place) { go(now.place); if (e.key !== Qt.Key_Space) leave() }
            else fold(now.section, !folded(now.section))
        } else if (now && now.place && menu) menuOf(now.place, 40, focusY + 24)
        else if (e.key === Qt.Key_Escape) leave()
        else return
        e.accepted = true
    }
    property real focusY: 0
    function seeAt(it) {      // the thing that has the keys is brought into view
        const y = it.mapToItem(col, 0, 0).y
        if (y < flick.contentY) flick.contentY = Math.max(-flick.topMargin, y - 8)
        else if (y + it.height > flick.contentY + flick.height) flick.contentY = y + it.height + 8 - flick.height
        focusY = it.mapToItem(root, 0, 0).y
    }

    function go(p) {
        if (p.search) { to.search(p.search); return }
        if (p.mounted === false) { if (p.device && picker.isManager) to.mountAndOpen(p.device) }
        else if (p.path) to.navigate(p.path, true)
    }
    function menuOf(p, x, y) {
        if (!picker.isManager) return
        if (p.search) searchContextRequested(p, x, y)
        else if (p.group !== "tag") placeContextRequested(p, x, y)
    }

    Rectangle { anchors.fill: parent; color: Theme.sheet }
    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: shelf.visible ? shelf.top : parent.bottom; leftMargin: 8; rightMargin: 8 }
        topMargin: 8; bottomMargin: 8
        contentWidth: width; contentHeight: col.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            width: parent.width
            Repeater {
                model: root.groups
                Column {
                    id: group
                    required property var modelData
                    readonly property bool closed: root.folded(modelData.id)
                    width: col.width
                    bottomPadding: closed ? 4 : 12
                    Item {
                        id: title
                        readonly property bool focused: root.activeFocus && root.cursor === "head:" + group.modelData.id
                        onFocusedChanged: if (focused) root.seeAt(title)
                        width: parent.width; height: 28
                        Accessible.role: Accessible.Button
                        Accessible.name: group.modelData.name
                        Accessible.description: group.closed ? I18n.tr("Folded") : I18n.tr("Unfolded")
                        Accessible.onPressAction: root.fold(group.modelData.id, !group.closed)
                        Text {
                            anchors { left: parent.left; leftMargin: 10; right: arrow.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
                            text: group.modelData.name; elide: Text.ElideRight; color: titleMa.containsMouse ? Theme.inkBright : Theme.dim
                            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
                        }
                        Icon {
                            id: arrow
                            visible: group.closed || titleMa.containsMouse || title.focused
                            anchors { right: parent.right; rightMargin: 9; verticalCenter: parent.verticalCenter }
                            name: group.closed ? "pan-end" : "pan-down"; size: 12; color: titleMa.containsMouse ? Theme.inkBright : Theme.dim
                        }
                        Corners { shown: title.focused; gap: 0 }
                        MouseArea { id: titleMa; anchors.fill: parent; hoverEnabled: true; onClicked: root.fold(group.modelData.id, !group.closed) }
                    }
                    Column {
                        id: rows
                        width: parent.width
                        Repeater {
                            model: group.closed ? [] : group.modelData.list
                            Place { list: group.modelData.list; holder: rows }
                        }
                    }
                }
            }
        }
    }

    component Place: Surface {
        id: row
        required property var modelData
        required property int index
        property var list: []
        property Item holder: null
        readonly property bool disk: modelData.group === "mount"
        readonly property bool moves: (modelData.group === "xdg" || modelData.group === "bookmark" || modelData.group === "trash") && !!modelData.path
        readonly property bool mounted: modelData.mounted !== false
        readonly property bool here: mounted && modelData.path !== "" && root.to.dir === modelData.path
        readonly property bool above: mounted && !here && modelData.path === root.under     // the open folder lies below it
        readonly property bool focused: root.activeFocus && root.cursor === root.keyOf(modelData)
        readonly property real used: disk && mounted && modelData.disk_total > 0 ? Math.max(0, Math.min(1, 1 - (modelData.disk_free || 0) / modelData.disk_total)) : -1
        readonly property bool takesDrop: root.picker.isManager && root.picker.dragActive && mounted && modelData.path !== "" && modelData.path !== root.picker.dragSourceDir
            && modelData.group !== "recent" && modelData.group !== "search" && !(modelData.group === "tag" && root.picker.archive !== "")
        readonly property bool dragOver: {
            if (!takesDrop) return false
            const p = row.mapToItem(null, 0, 0), x = root.picker.dragWinX, y = root.picker.dragWinY
            return x >= p.x && x <= p.x + row.width && y >= p.y && y <= p.y + row.height
        }
        onDragOverChanged: {
            if (dragOver) root.picker.setDragTarget({ kind: modelData.group === "trash" ? "trash" : modelData.group === "tag" ? "tag" : "dir", path: modelData.path, label: modelData.name || "" })
            else if (root.picker.dragTarget && root.picker.dragTarget.path === modelData.path) root.picker.setDragTarget(null)
        }
        onFocusedChanged: if (focused) root.seeAt(row)
        width: parent ? parent.width : 0; height: used >= 0 ? 56 : 28
        radius: Theme.radius * Style.row.radius
        opacity: root.dragPath !== "" && root.dragPath === modelData.path ? 0.5 : 1
        color: here || dragOver ? Style.row.on.fill : ma.containsMouse || above ? Theme.button : "transparent"
        border.width: dragOver ? Style.tile.on.line_width : 0; border.color: Style.tile.on.line
        Accessible.role: Accessible.ListItem
        Accessible.name: modelData.name || ""
        Accessible.description: used >= 0 ? room.text : ""
        Accessible.selected: here
        Accessible.onPressAction: root.go(modelData)

        Item {
            id: pic
            x: 10; width: 16; height: 28
            Icon { visible: row.modelData.group !== "tag"; anchors.centerIn: parent; name: root.icon(row.modelData); size: 16; color: row.here || row.above || ma.containsMouse ? Theme.inkBright : Theme.dim }
            Cut { visible: row.modelData.group === "tag"; anchors.centerIn: parent; width: 11; height: 11; size: Math.min(3, Theme.rTag); fill: row.modelData.color || "transparent"; line: Theme.line; lineWidth: 1 }
        }
        Text {
            id: name
            anchors { left: pic.right; leftMargin: 10; right: eject.visible ? eject.left : note.left; rightMargin: 8 }
            height: 28; verticalAlignment: Text.AlignVCenter
            text: row.modelData.name || ""; textFormat: Text.PlainText
            elide: Text.ElideRight
            color: row.here || row.above || ma.containsMouse ? Theme.inkBright : row.mounted ? Theme.ink : Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: row.here ? Font.DemiBold : Font.Normal
        }
        Text {
            id: note
            anchors { right: parent.right; rightMargin: 10 }
            height: 28; verticalAlignment: Text.AlignVCenter
            text: row.modelData.group === "trash" && root.trashed > 0 ? String(root.trashed) : ""
            color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        Text {
            id: room
            visible: row.used >= 0
            anchors { left: name.left; right: parent.right; rightMargin: 10 }
            y: 25; elide: Text.ElideRight
            text: visible ? I18n.trc("disk", "%1 free").arg(root.say.size(row.modelData.disk_free || 0)) : ""
            color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        TickRuler {
            visible: row.used >= 0
            anchors { left: name.left; right: parent.right; rightMargin: 10 }
            y: 44; height: 6; tick: 6; gap: 5; major: 0; marked: false
            value: Math.max(0, row.used)
            color: row.used >= 0.9 ? Theme.redBright : row.here ? Theme.inkBright : Theme.dim
        }
        Rectangle {      // where the dragged place will come
            visible: root.dragPath !== "" && root.dragTo === row.index && row.list.some(p => p.path === root.dragPath) && root.dragPath !== row.modelData.path
            y: row.list.findIndex(p => p.path === root.dragPath) > row.index ? 0 : parent.height - height
            width: parent.width; height: 2; color: Theme.accent
        }
        Glide { on: ma.containsMouse && root.dragPath === ""; radius: row.radius }
        Corners { shown: row.focused; gap: 0 }
        Tip { item: row; text: name.truncated ? name.text : ""; hovered: ma.containsMouse && root.dragPath === ""; delay: 700 }

        MouseArea {
            id: ma
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: row.moves
            acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
            property real pressY: 0
            property bool moved: false
            onPressed: mouse => { moved = false; pressY = mouse.y }
            onPositionChanged: mouse => {
                if (!(mouse.buttons & Qt.LeftButton) || !row.moves || root.picker.dragActive) return
                if (!moved && Math.abs(mouse.y - pressY) > 6) { moved = true; root.dragPath = row.modelData.path }
                if (moved) root.dragTo = Math.max(0, Math.min(row.list.length - 1, Math.floor(mapToItem(row.holder, mouse.x, mouse.y).y / 28)))
            }
            onCanceled: { root.dragPath = ""; root.dragTo = -1 }
            onReleased: {
                const goal = root.dragTo >= 0 ? row.list[root.dragTo] : null
                root.dragPath = ""; root.dragTo = -1
                if (!moved || !goal || goal.path === row.modelData.path) return
                const paths = root.all.map(p => p.path)
                const at = Math.max(0, paths.indexOf(goal.path))
                paths.splice(paths.indexOf(row.modelData.path), 1)
                paths.splice(at, 0, row.modelData.path)
                root.picker.reorderPlaces(paths)
            }
            onClicked: mouse => {
                if (moved) { moved = false; return }
                const p = row.modelData
                if (mouse.button === Qt.RightButton) { const at = mapToItem(root, mouse.x, mouse.y); root.menuOf(p, at.x, at.y) }
                else if (mouse.button === Qt.MiddleButton) { if (row.mounted && p.path && !p.search && root.picker.isManager) root.picker.openInNewTab(p.path) }
                else root.go(p)
            }
        }
        GlyphButton {
            id: eject
            visible: row.disk && root.picker.isManager && !!row.modelData.device && row.mounted && row.modelData.removable === true
            anchors { right: parent.right; rightMargin: 2 }
            quiet: true; icon: "media-eject"; tip: I18n.tr("Take the disk out safely"); activeFocusOnTab: false
            onClicked: root.picker.unmountDevice(row.modelData.device, true)
        }
    }

    Surface {      // there while the shelf holds something, or something is carried that could be put on it
        id: shelf
        readonly property int held: (Shelf.items || []).length
        readonly property bool offers: root.picker.dragActive && root.picker.archive === ""
        readonly property bool over: {
            if (!offers || !visible) return false
            const p = shelf.mapToItem(null, 0, 0), x = root.picker.dragWinX, y = root.picker.dragWinY
            return x >= p.x && x <= p.x + width && y >= p.y && y <= p.y + height
        }
        onOverChanged: {
            if (over) root.picker.setDragTarget({ kind: "shelf", path: "shelf:", label: I18n.tr("Shelf") })
            else if (root.picker.dragTarget && root.picker.dragTarget.path === "shelf:") root.picker.setDragTarget(null)
        }
        visible: root.picker.isManager && (held > 0 || offers)
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 8 }
        height: 40; radius: Theme.radius * Style.tile.radius
        color: over || shelfMa.containsMouse || Shelf.open ? Style.tile.hover.fill : Theme.well
        border.width: over ? Style.tile.on.line_width : Theme.border; border.color: over ? Style.tile.on.line : Style.tile.line
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: I18n.tr("Shelf")
        Keys.onReturnPressed: Shelf.show()
        Keys.onSpacePressed: Shelf.show()
        Icon { id: shelfIcon; x: 10; anchors.verticalCenter: parent.verticalCenter; name: "kvarts-shelf"; size: 16; color: Theme.inkBright }
        Text {
            anchors { left: shelfIcon.right; leftMargin: 10; verticalCenter: parent.verticalCenter }
            text: shelf.offers ? I18n.tr("Put on the shelf") : I18n.tr("Shelf"); color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        }
        Text {
            visible: shelf.held > 0
            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            text: String(shelf.held); color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        Glide { on: shelfMa.containsMouse; radius: shelf.radius }
        Corners { shown: shelf.activeFocus }
        MouseArea { id: shelfMa; anchors.fill: parent; hoverEnabled: true; onClicked: Shelf.show() }
    }
    Rectangle { anchors { top: parent.top; bottom: parent.bottom; right: parent.right } width: 1; color: Theme.line }
}
