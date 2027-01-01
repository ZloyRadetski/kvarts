import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// What is known about the chosen file or files, and what can be done with them; when nothing is chosen, what kinds of files
// the folder is made of (a press on one leaves only that kind).
Rectangle {
    id: root
    required property var picker
    required property Words say
    signal lookRequested()
    signal renameRequested()
    signal menuRequested(var rows, real gx, real gy)
    color: Theme.sheet

    readonly property var paths: picker.selRev >= 0 ? picker.selectedPaths || [] : []
    readonly property var chosen: picker.entries.length >= 0 ? paths.slice(0, 200).map(p => picker.entryByPath(p)).filter(e => e) : []
    readonly property var e: chosen.length === 1 ? chosen[0] : null
    readonly property var m: e && picker.meta && picker.meta.path === e.path ? picker.meta : null
    readonly property var pkg: m && m.kvarts_pkg ? m.kvarts_pkg : null
    readonly property var known: e && picker.peekRev >= 0 ? picker.peekOf(e.path) : null

    // the pictures of what is shown here: the views ask only for what they show themselves
    function wantThumbs() {
        if (e && !known && picker.requestPeek && (e.is_dir || e.kind === "image" || e.kind === "text" || (e.kind === "video" && picker.videoThumbs))) {
            picker.requestPeek([e.path])
        }
        const want = known && known.pics ? known.pics.slice(0, 2) : chosen.slice(0, 3).filter(e => (e.kind === "image" || e.kind === "video") && !e.thumb).map(e => e.path)
        const missing = want.filter(p => !picker.thumbOf(p))
        if (missing.length > 0) picker.requestThumbs(missing)
    }
    onKnownChanged: Qt.callLater(wantThumbs)
    onChosenChanged: Qt.callLater(wantThumbs)

    readonly property var facts: {
        const out = []
        const add = (name, value) => { if (value) out.push({ name: name, value: String(value) }) }
        if (chosen.length > 1) {
            add(I18n.tr("Chosen"), paths.length)
            add(I18n.tr("Size"), say.size(chosen.reduce((n, e) => n + (e.is_dir ? 0 : e.size), 0)))
        } else if (!e) {
            return out
        } else {
            const x = m || {}
            if (e.is_dir) add(I18n.tr("Contents"), known ? say.items(known.count || 0) : "")
            else add(I18n.tr("Size"), say.size(e.size))
            if (x.width > 0) add(I18n.tr("Dimensions"), x.width + "×" + x.height)
            add(I18n.tr("Length"), say.duration(x.duration_ms))
            add(I18n.tr("Title"), x.title)
            add(I18n.tr("Artist"), x.artist)
            add(I18n.tr("Album"), x.album)
            add(I18n.tr("Codec"), x.codec)
            if (x.bitrate_kbps > 0) add(I18n.tr("Bitrate"), I18n.tr("%1 kbit/s").arg(x.bitrate_kbps))
            add(I18n.trc("file column", "Modified"), say.date(e.mtime))
            if (!e.is_dir) add(I18n.tr("Type"), x.mime || e.mime)
        }
        return out
    }

    Rectangle { width: 1; height: parent.height; color: Theme.line }
    Flickable {
        anchors.fill: parent
        contentWidth: width; contentHeight: col.implicitHeight + 36
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            x: 18; y: 18
            width: parent.width - 36

            Column {      // nothing is chosen
                visible: root.chosen.length === 0
                width: parent.width
                SectionLabel { text: I18n.tr("In this folder") }
                Item { width: 1; height: 6 }
                Text {
                    visible: (root.picker.facts.shares || []).length === 0
                    width: parent.width; wrapMode: Text.Wrap
                    text: root.picker.facts.dirs > 0 ? I18n.tr("Only folders.") : I18n.tr("It is empty.")
                    color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                Repeater {
                    model: root.chosen.length === 0 ? root.picker.facts.shares || [] : []
                    Surface {
                        id: share
                        required property var modelData
                        readonly property bool on: root.picker.kindFilter === modelData.kind
                        function press() { root.picker.setKind(modelData.kind) }
                        width: col.width; height: 40
                        radius: Theme.radius * Style.row.radius
                        color: on ? Style.row.on.fill : shareMa.containsMouse ? Theme.button : "transparent"
                        Glide { on: shareMa.containsMouse }
                        border.width: on ? Style.tile.on.line_width : 0; border.color: Style.tile.on.line
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: root.say.kinds(modelData.kind) + ", " + modelData.count
                        Accessible.checkable: true; Accessible.checked: on
                        Accessible.onPressAction: press()
                        Keys.onReturnPressed: press()
                        Keys.onSpacePressed: press()
                        Text { id: sName; x: 10; y: 6; text: root.say.kinds(share.modelData.kind); color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                        Text {
                            anchors { right: parent.right; rightMargin: 10; baseline: sName.baseline }
                            text: share.modelData.count + " · " + root.say.size(share.modelData.bytes); color: Theme.dim
                            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                        }
                        TickRuler {
                            anchors { left: parent.left; right: parent.right; margins: 10 }
                            y: 28; height: 6; tick: 6; gap: 4; major: 0; marked: false
                            color: Theme.dim; value: root.picker.facts.bytes > 0 ? Math.max(0.02, share.modelData.bytes / root.picker.facts.bytes) : 0
                        }
                        Corners { shown: share.activeFocus }
                        MouseArea { id: shareMa; anchors.fill: parent; hoverEnabled: true; onClicked: share.press() }
                    }
                }
                Text {
                    topPadding: 14
                    width: parent.width; wrapMode: Text.Wrap
                    text: I18n.tr("Choose a file to see what is known about it.")
                    color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                }
            }

            Item {
                visible: root.chosen.length > 0
                width: parent.width; height: 176
                Corners { shown: true; anchors.fill: parent; gap: 0; arm: 12; color: Theme.dim }
                FileArt {
                    visible: root.chosen.length === 1
                    anchors { fill: parent; margins: 12 }
                    picker: root.picker; entry: root.e
                    whole: true; back: root.color
                }
                Repeater {      // several: a fan of the first ones
                    model: root.chosen.length > 1 ? root.chosen.slice(0, 3) : []
                    Cut {
                        required property var modelData
                        required property int index
                        x: 12 + index * 38; y: 9 + index * 30; width: 150; height: 98
                        size: Theme.rCtl; fill: Theme.sheet
                        FileArt { anchors { fill: parent; margins: 3 } picker: root.picker; entry: parent.modelData; back: Theme.sheet }
                    }
                }
            }

            Item { width: 1; height: 14 }
            Text {
                visible: root.chosen.length > 0
                width: parent.width; textFormat: Text.PlainText
                text: root.chosen.length > 1 ? root.say.items(root.paths.length) : root.e ? root.e.name : ""
                wrapMode: Text.WrapAnywhere; maximumLineCount: 3; elide: Text.ElideRight
                color: Theme.inkBright
                font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold
            }
            Text {
                width: parent.width; topPadding: 2; bottomPadding: 12
                visible: root.e !== null
                text: root.e ? root.say.kind(root.e) : ""
                color: Theme.dim
                font.family: Theme.fontUi; font.pixelSize: Theme.fNote
            }
            Item { width: 1; height: 12; visible: root.chosen.length > 1 }

            Surface {      // a package of Kvarts says what it is and what it may do
                visible: root.pkg !== null
                width: parent.width; height: pkgCol.implicitHeight + 20
                radius: Theme.rTile; color: Theme.well
                border.width: Theme.border; border.color: Theme.line
                Column {
                    id: pkgCol
                    readonly property var p: root.pkg || ({})
                    x: 12; y: 10; width: parent.width - 24; spacing: 4
                    Text { text: I18n.tr("KVARTS PACKAGE"); color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.letterSpacing: Theme.track }
                    Text { width: parent.width; elide: Text.ElideRight; text: pkgCol.p.name || pkgCol.p.id || ""; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold }
                    Text { width: parent.width; elide: Text.ElideRight; text: [pkgCol.p.slot, pkgCol.p.version, pkgCol.p.author].filter(x => x).join(" · "); color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    Text { width: parent.width; visible: text !== ""; wrapMode: Text.Wrap; text: pkgCol.p.description || ""; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    Text { width: parent.width; visible: (pkgCol.p.permissions || []).length > 0; wrapMode: Text.Wrap; text: I18n.tr("Permissions") + ": " + (pkgCol.p.permissions || []).join(", "); color: Theme.gold; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                }
            }
            Item { width: 1; height: 10; visible: root.pkg !== null }

            Repeater {
                model: root.facts
                Item {
                    required property var modelData
                    width: col.width; height: 28
                    Text { id: fn; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData.name; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    Text {
                        anchors { left: fn.right; leftMargin: 12; right: parent.right; verticalCenter: parent.verticalCenter }
                        horizontalAlignment: Text.AlignRight; elide: Text.ElideMiddle
                        text: parent.modelData.value; color: Theme.ink
                        font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
                }
            }

            Row {      // the tags of what is chosen: a press puts one on or takes it away
                id: tags
                visible: root.chosen.length > 0 && root.picker.isManager && !root.picker.isTrash && root.picker.archive === ""
                topPadding: 12
                spacing: Math.floor((col.width - 7 * 28) / 6)
                Repeater {
                    model: root.say.tags
                    GlyphButton {
                        id: dot
                        required property var modelData
                        readonly property bool has: root.chosen.length > 0 && root.chosen.every(e => (e.tags || []).indexOf(modelData.id) >= 0)
                        width: 28; height: 28; quiet: true
                        tip: modelData.text; chosen: has
                        onClicked: root.picker.setTag(root.paths.slice(), modelData.id, !has)
                        Cut { anchors.centerIn: parent; width: 14; height: 14; size: Math.min(4, Theme.rTag); fill: dot.modelData.color; line: Theme.line; lineWidth: 1 }
                        Icon { visible: dot.has; anchors.centerIn: parent; name: "object-select"; size: 12; color: Theme.paper }
                    }
                }
            }
            Item { width: 1; height: 14; visible: main.visible }
            Row {
                id: main
                visible: root.e !== null && !root.picker.isTrash
                spacing: Theme.s2
                readonly property real part: root.e && root.e.is_dir ? col.width : (col.width - spacing) / 2
                TextButton { width: main.part; asWritten: true; on: root.picker.isManager; text: I18n.tr("Open"); onClicked: root.picker.activate(root.e) }
                TextButton { width: main.part; asWritten: true; visible: !!root.e && !root.e.is_dir; text: I18n.trc("file manager", "Look"); onClicked: root.lookRequested() }
            }
            Item { width: 1; height: 10 }
            Repeater {
                model: {
                    if (!root.picker.isManager || root.chosen.length === 0) return []
                    const p = root.picker, out = []
                    if (p.isTrash) return [{ text: I18n.tr("Restore"), icon: "edit-undo", run: () => p.restoreSelected() }]
                    const real = p.archive === ""
                    if (root.e && root.e.kind === "image" && real) out.push({ text: I18n.tr("Set as wallpaper"), icon: "wallpaper", run: () => Config.set("wallpaper.path", root.e.path) })
                    if (root.e && !root.e.is_dir) out.push({ text: I18n.tr("Open with…"), icon: "view-grid", run: () => p.showOpenWith(root.e.path) })
                    if (real) out.push({ text: I18n.tr("Put on the shelf"), icon: "kvarts-shelf", run: () => Shelf.add(root.paths.slice(), true) })
                    if (real && root.chosen.length > 1) {
                        if (!p.fixed) out.push({ text: I18n.tr("Rename all…"), icon: "edit-rename", key: "F2", run: () => root.renameRequested() })
                        if (!p.fixed && !p.isList && p.formats && (p.formats.pack || []).length > 0) out.push({ text: I18n.tr("Compress"), icon: "kind-archive", unfold: () => p.formats.pack.map(f => ({ text: "." + f, run: () => p.compressSelected(null, f) })) })
                        if (!p.fixed) out.push({ text: I18n.tr("Move to…"), icon: "folder", run: () => p.sendTo(false) })
                        out.push({ text: I18n.tr("Copy to…"), icon: "edit-copy", run: () => p.sendTo(true) })
                    }
                    if (real && !p.fixed) out.push({ text: I18n.tr("Move to Trash"), icon: "user-trash", key: "Del", run: () => p.trashSelected() })
                    return out
                }
                Surface {
                    id: act
                    required property var modelData
                    function press() {
                        if (!modelData.unfold) { modelData.run(); return }
                        const at = act.mapToItem(root, 0, act.height)
                        root.menuRequested(modelData.unfold(), at.x, at.y)
                    }
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.text
                    Accessible.onPressAction: press()
                    Keys.onReturnPressed: press()
                    Keys.onSpacePressed: press()
                    Corners { shown: act.activeFocus; gap: 0 }
                    width: col.width; height: Theme.itemH
                    radius: Theme.rCtl
                    border.width: 0
                    color: actMa.containsMouse ? Theme.button : "transparent"
                    Glide { on: actMa.containsMouse }
                    Icon { x: 8; anchors.verticalCenter: parent.verticalCenter; name: parent.modelData.icon; size: 16; color: actMa.containsMouse ? Theme.inkBright : Theme.dim }
                    Text { x: 34; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData.text; color: actMa.containsMouse ? Theme.inkBright : Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                    Text { anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } text: parent.modelData.key || ""; color: actMa.containsMouse ? Theme.ink : Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    Icon { visible: !!parent.modelData.unfold; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } name: "pan-down"; size: 12; color: actMa.containsMouse ? Theme.ink : Theme.dim }
                    MouseArea { id: actMa; anchors.fill: parent; hoverEnabled: true; onClicked: act.press() }
                }
            }
        }
    }
}
