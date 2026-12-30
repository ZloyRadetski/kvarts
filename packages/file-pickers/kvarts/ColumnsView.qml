import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Columns: the folders one came through on the left, the open one, and what is in the chosen folder on the right.
// Only the open one takes files (choosing, dragging, menus); a click in another opens it there.
Item {
    id: root
    required property var picker
    required property Words say
    required property var carrier
    readonly property real scroll: main.scroll
    readonly property real tall: main.tall
    signal contextRequested(var entry, real gx, real gy)
    readonly property bool sure: main.sure
    function menuByKey() { main.menuByKey() }

    readonly property int fit: Math.max(1, Math.floor(width / 210))
    readonly property var chosen: {
        const p = picker.selRev >= 0 && picker.selectedPaths.length === 1 ? picker.entryByPath(picker.selectedPaths[0]) : null
        return p && p.is_dir ? p : null
    }
    readonly property bool ahead: chosen !== null && fit > 1
    // the folders above the open one, the nearest last; only as many as there is room for
    readonly property var above: {
        const out = []
        let d = picker.archive !== "" ? "/" : picker.dir
        while (d && d !== "/" && out.length < fit - 1 - (fit > 1 ? 1 : 0)) {
            const up = d.slice(0, d.lastIndexOf("/")) || "/"
            out.unshift({ dir: up, open: d })
            d = up
        }
        return out
    }
    readonly property real one: width / (above.length + 1.5 + (ahead ? 1 : 0))

    property string stepped: ""              // entered with the arrow: its first file is chosen once it is listed
    Connections {
        target: root.picker
        function onEntriesChanged() {
            if (root.stepped === "" || root.stepped !== root.picker.dir) return
            root.stepped = ""
            if (root.picker.entries.length > 0 && root.picker.selectedPaths.length === 0) Qt.callLater(main.choose, 0, false)
        }
    }

    function step(dx, dy, extend) {
        if (dx > 0 && dy === 0) { if (chosen && chosen.is_dir) { stepped = chosen.path; picker.navigate(chosen.path, true) } }
        else if (dx < 0 && dy === 0) picker.goUp()
        else main.step(0, dy, extend)
    }
    function page(way, extend) { main.page(way, extend) }
    function choose(i, extend) { main.choose(i, extend) }
    function activateFocused() { main.activateFocused() }

    Row {
        anchors.fill: parent
        Repeater {
            model: root.above
            Side {
                required property var modelData
                width: root.one; height: root.height
                dir: modelData.dir
                open: modelData.open
            }
        }
        Item {
            width: root.one * 1.5; height: root.height
            Head { id: mainHead; width: parent.width; title: root.nameOf(root.picker.dir); count: root.picker.entries.length }
            FileScroll {
                id: main
                anchors { fill: parent; topMargin: mainHead.height }
                picker: root.picker; say: root.say; carrier: root.carrier
                active: root.visible
                gripAt: (c, x, y) => x >= 6 && x <= 40 + fm.advanceWidth(c.e.name)
                onContextRequested: (entry, gx, gy) => { const p = main.mapToItem(root, gx, gy); root.contextRequested(entry, p.x, p.y) }
                build: () => ({
                    rows: picker.entries.map((e, i, all) => ({ kind: "cells", y: 4 + i * 30, h: 30, up: i > 0 ? all[i - 1].path : "", down: i + 1 < all.length ? all[i + 1].path : "",
                                                               cells: [{ i: i, e: e, x: 6, w: width - 12 }] })),
                    tall: picker.entries.length * 30 + 12
                })
                line: Item {
                    id: line
                    readonly property var row: parent ? parent.row : null
                    readonly property var cell: row ? row.cells[0] : null
                    Line {
                        x: 6; width: main.width - 12
                        e: line.cell ? line.cell.e : null
                        lit: !!line.cell && main.hovered === line.cell.i
                        readonly property bool picked: !!e && root.picker.selRev >= 0 && root.picker.isSelected(e.path)
                        chosen: picked || !!line.cell && main.dropAt === line.cell.i
                        above: picked && line.row.up !== "" && root.picker.isSelected(line.row.up)
                        below: picked && line.row.down !== "" && root.picker.isSelected(line.row.down)
                        framed: chosen
                    }
                }
            }
            Rectangle { anchors { right: parent.right; top: parent.top; bottom: parent.bottom } width: 1; color: Theme.line; visible: root.ahead }
        }
        Side { visible: root.ahead; width: root.one; height: root.height; dir: root.ahead ? root.chosen.path : ""; last: true }
    }

    function nameOf(dir) { return dir.slice(dir.lastIndexOf("/") + 1) || "/" }

    FontMetrics { id: fm; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }

    component Head: Item {
        property string title: ""
        property int count: 0
        height: 34
        Text {
            anchors { left: parent.left; leftMargin: 16; right: num.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            text: parent.title; elide: Text.ElideRight; color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold
        }
        Text {
            id: num
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            text: parent.count > 0 ? String(parent.count) : ""; color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Theme.line }
    }

    component Line: Item {
        id: l
        property var e: null
        property bool lit: false
        property bool chosen: false
        property bool framed: false
        property bool above: false           // the neighbour is chosen too: one frame goes around both
        property bool below: false
        height: 30
        clip: above || below
        Accessible.role: Accessible.ListItem
        Accessible.name: e ? e.name + ", " + root.say.kind(e) : ""
        Accessible.selected: chosen
        opacity: e && root.picker.isManager && root.picker.isCut(e.path) ? 0.5 : 1
        Surface {
            y: l.above ? -20 : 0
            width: parent.width; height: parent.height + (l.above ? 20 : 0) + (l.below ? 20 : 0)
            radius: Theme.radius * Style.row.radius
            color: l.chosen ? Style.row.on.fill : l.lit ? Theme.button : "transparent"
            border.width: l.framed ? Style.tile.on.line_width : 0; border.color: Style.tile.on.line
        }
        Icon {
            id: ico
            anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
            name: l.e ? root.say.glyph(l.e) : ""; size: 16; color: l.chosen || l.lit ? Theme.inkBright : Theme.dim
        }
        Text {
            id: name
            visible: !edit.active
            anchors { left: ico.right; leftMargin: 10; right: end.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            text: l.e ? l.e.name : ""; elide: Text.ElideMiddle; color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        }
        TagDots { id: dots; anchors { right: end.left; rightMargin: 8; verticalCenter: parent.verticalCenter } visible: name.implicitWidth + width < name.width && !edit.active; say: root.say; entry: l.e }
        Tip { item: l; text: name.truncated ? name.text : ""; hovered: l.lit; delay: 700 }
        Loader {
            id: edit
            active: l.framed && !!l.e && root.picker.renamingPath === l.e.path
            anchors { left: ico.right; leftMargin: 4; right: end.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            sourceComponent: NameEdit { picker: root.picker; entry: l.e }
        }
        Item {
            id: end
            anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
            width: l.e && l.e.is_dir ? 12 : sz.implicitWidth; height: 14
            Icon { visible: !!l.e && l.e.is_dir; anchors.centerIn: parent; name: "pan-end"; size: 12; color: l.chosen ? Theme.inkBright : Theme.dim }
            Text { id: sz; visible: !!l.e && !l.e.is_dir; text: l.e && !l.e.is_dir ? root.say.size(l.e.size) : ""; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
        }
    }

    // a folder that is not the open one
    component Side: Item {
        id: side
        property string dir: ""
        property string open: ""
        property bool last: false
        property var list: []
        onDirChanged: ask()
        Component.onCompleted: ask()
        onVisibleChanged: ask()
        function ask() {
            if (!root.visible || !visible || !dir) return
            root.picker.listBeside(dir)
        }
        Connections {
            target: root.picker
            function onBesideListed(dir, entries) {
                if (dir !== side.dir) return
                side.list = entries
                const at = entries.findIndex(e => e.path === side.open)
                if (at >= 0) Qt.callLater(() => lines.positionViewAtIndex(at, ListView.Contain))
            }
        }
        Connections { target: root; function onVisibleChanged() { side.ask() } }
        Head { id: head; width: parent.width; title: root.nameOf(side.dir); count: side.list.length }
        ListView {
            id: lines
            anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: parent.bottom; leftMargin: 6; rightMargin: 6; topMargin: 4 }
            clip: true
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            model: side.list
            delegate: Line {
                id: ln
                required property var modelData
                width: ListView.view.width
                e: modelData
                lit: ma.containsMouse
                chosen: modelData.path === side.open
                MouseArea {
                    id: ma
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (ln.modelData.is_dir) root.picker.navigate(ln.modelData.path, true)
                        else root.picker.openAt(side.dir, ln.modelData.path)
                    }
                }
            }
        }
        Rectangle { visible: !side.last; anchors { right: parent.right; top: parent.top; bottom: parent.bottom } width: 1; color: Theme.line }
    }
}
