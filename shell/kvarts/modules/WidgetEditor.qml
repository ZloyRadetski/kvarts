import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The widget editor, around the desktop that is made smaller for it (Widgets.qml, `view`): the tools above, the layers
// under it, and a fixed panel on the right with the widgets, the depth and the presets. Nothing of it lies over the
// desktop but the names of the X-ray. It is built when the editor opens and goes with it.
// Widgets.qml asks it where a carried widget would land (`landingAt`) and shows a widget's settings in `optionsSlot`.
Item {
    id: editor
    required property var host              // Widgets.qml
    readonly property alias optionsSlot: slot
    property string tab: "widgets"
    opacity: host.shrink
    enabled: host.editing
    Component.onCompleted: host.overlay = editor
    Component.onDestruction: if (host) host.overlay = null

    readonly property real leftX: host.areaLeft + Theme.s3
    readonly property real leftW: host.areaRight - host.areaLeft - host.sideW - 3 * Theme.s3
    readonly property var sheets: [I18n.tr("Backdrop"), I18n.tr("Behind it"), I18n.tr("Subject"), I18n.tr("In front")]
    readonly property string found: editor.host.net.shown.toString()

    // where a widget let go at `p` (in the window) goes: { layer, at } (Widgets.qml, `landing`) or null.
    // `placed`: it is on the desktop already, so it can also be taken off
    function landingAt(p, placed) {
        const inside = i => { const q = i.mapFromItem(null, p.x, p.y); return q.x >= 0 && q.y >= 0 && q.x <= i.width && q.y <= i.height }
        if (inside(side)) return placed ? { layer: "remove", at: -1 } : null
        if (inside(frontColumn)) return { layer: "front", at: frontColumn.placeAt(p) }
        if (inside(backColumn)) return { layer: "behind", at: backColumn.placeAt(p) }
        if (!host.xray || !inside(frame)) return null
        return { layer: p.x < host.onSheet(2, host.width / 2, host.height / 2).x ? "behind" : "front", at: -1 }
    }

    component Label: Text { color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; elide: Text.ElideRight }
    component Note: Text { color: Theme.dim; wrapMode: Text.Wrap; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }

    // ---- the edge of the small desktop
    Rectangle {     // own: an outline, not a plate
        id: frame
        x: editor.host.viewX - 1; y: editor.host.viewY - 1
        width: editor.host.width * editor.host.viewK + 2; height: editor.host.height * editor.host.viewK + 2
        color: "transparent"; border.width: 1; border.color: Theme.faint
    }

    // ---- the tools
    Item {
        x: editor.leftX; y: editor.host.areaTop + Theme.s3 - (1 - editor.host.shrink) * Theme.s4
        width: editor.leftW; height: editor.host.headH
        Label {
            anchors { left: parent.left; right: mode.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            text: editor.host.screen ? editor.host.screen.model || editor.host.screen.name : ""
            font.pixelSize: Theme.fTitle; font.weight: Font.Bold
        }
        Segmented {
            id: mode
            anchors.centerIn: parent
            width: 260
            options: [{ id: "desktop", text: I18n.tr("Desktop") }, { id: "xray", text: I18n.tr("X-ray") }]
            current: editor.host.xray ? "xray" : "desktop"
            onPicked: id => editor.host.xray = id === "xray"
        }
        Row {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            spacing: Theme.s2
            GlyphButton { icon: "edit-undo"; tip: I18n.tr("Undo"); shortcut: "Ctrl+Z"; enabled: editor.host.past.length > 0; onClicked: editor.host.undo() }
            GlyphButton { icon: "edit-redo"; tip: I18n.tr("Redo"); shortcut: "Ctrl+Y"; enabled: editor.host.future.length > 0; onClicked: editor.host.redo() }
            TextButton { text: I18n.tr("Done"); on: true; onClicked: editor.host.editing = false }
        }
    }

    // ---- the names of the sheets, over their upper left corners
    Repeater {
        model: editor.host.apart > 0 ? editor.sheets : []
        Row {
            required property string modelData
            required property int index
            readonly property point at: editor.host.onSheet(index, 0, 0)
            x: at.x; y: at.y - height - 6      // not rounded: the names would jerk behind the turning sheets
            z: 2
            spacing: 6
            opacity: editor.host.apart
            Text { anchors.baseline: name.baseline; text: "0" + (parent.index + 1); color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
            Label { id: name; text: parent.modelData; font.weight: Font.DemiBold }
        }
    }
    Note {
        visible: editor.host.apart > 0
        opacity: editor.host.apart
        x: frame.x + Theme.s3; y: frame.y + frame.height - height - Theme.s3
        width: frame.width - 2 * Theme.s3; horizontalAlignment: Text.AlignHCenter
        text: I18n.tr("Drag a widget onto another layer to send it behind or bring it in front.")
    }

    // ---- the layers, the nearest first
    component Chips: Item {
        id: column
        property string home               // "front" | "behind"
        property string title
        property var list: []                // the topmost first
        readonly property var landing: editor.host.landing
        readonly property bool aimed: landing !== null && landing.layer === home
        height: parent.height
        // before which chip a widget let go at `p` comes
        function placeAt(p) {
            const q = flow.mapFromItem(null, p.x, p.y)
            for (let i = 0; i < chips.count; i++) {
                const c = chips.itemAt(i)
                if (c && q.y < c.y + c.height && (q.x < c.x + c.width / 2 || q.y < c.y)) return i
            }
            return chips.count
        }
        Cut { anchors.fill: parent; size: Theme.rTile; fill: column.aimed ? Theme.raised : Theme.well; line: column.aimed ? Theme.accent : Theme.line; lineWidth: column.aimed ? 2 : 1 }
        Label { id: head; x: 10; y: 8; width: parent.width - 20; text: column.title; font.pixelSize: Theme.fNote; color: Theme.ink }
        Flickable {
            anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: parent.bottom; margins: 8; topMargin: 6 }
            contentHeight: flow.height; clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
            Flow {
                id: flow
                width: parent.width; spacing: 6
                Repeater {
                    id: chips
                    model: column.list
                    Cut {
                        id: chip
                        required property var modelData
                        required property int index
                        readonly property bool picked: editor.host.selected === modelData.uid
                        width: Math.min(chipName.implicitWidth + 20, flow.width); height: Theme.ctlH; size: Theme.rCtl
                        readonly property var look: picked ? Style.tile.on : chipArea.containsMouse ? Style.tile.hover : Style.tile
                        fill: look.fill
                        line: look.line; lineWidth: look.line_width
                        opacity: editor.host.hand && editor.host.hand.uid === modelData.uid ? 0.4 : 1
                        Label { id: chipName; anchors.centerIn: parent; width: Math.min(implicitWidth, parent.width - 16); text: editor.host.nameOf(chip.modelData.kind) }
                        // where the one in the hand comes in
                        Rectangle { visible: column.aimed && column.landing.at === chip.index; x: -4; width: 2; height: parent.height; color: Theme.accent }
                        MouseArea {
                            id: chipArea
                            anchors.fill: parent
                            hoverEnabled: true; preventStealing: true
                            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                            property point from
                            onPressed: m => { from = Qt.point(m.x, m.y); editor.host.selected = chip.modelData.uid }
                            onPositionChanged: m => {
                                if (pressed && (editor.host.hand || Math.hypot(m.x - from.x, m.y - from.y) > 6)) editor.host.carry(chip.modelData, mapToItem(null, m.x, m.y))
                            }
                            // later: the change builds the chips anew, this one included
                            onReleased: if (editor.host.hand) Qt.callLater(editor.host.letGo)
                            onCanceled: { editor.host.landing = null; Qt.callLater(editor.host.letGo) }
                        }
                    }
                }
            }
        }
    }
    component Thumb: Item {
        id: thumb
        property string title
        property url picture
        property string empty
        width: 116; height: parent.height
        Cut { anchors.fill: parent; size: Theme.rTile; fill: Theme.well; line: Theme.line }
        Label { x: 10; y: 8; width: parent.width - 20; text: thumb.title; font.pixelSize: Theme.fNote; color: Theme.ink }
        Image {
            anchors { fill: parent; margins: 10; topMargin: 30 }
            source: thumb.picture; asynchronous: true; fillMode: Image.PreserveAspectFit; sourceSize.width: 200
        }
        Note { visible: thumb.picture.toString() === ""; anchors { fill: parent; margins: 10; topMargin: 30 } text: thumb.empty; elide: Text.ElideRight }
    }
    // over the outlines of the widgets that hang below the edge
    Rectangle { x: strip.x; y: strip.y; width: strip.width; height: strip.height; color: Theme.sheet }
    Row {
        id: strip
        x: editor.leftX; y: editor.host.areaBottom - Theme.s3 - height + (1 - editor.host.shrink) * Theme.s4
        width: editor.leftW; height: editor.host.stripH
        spacing: Theme.s2
        readonly property real chipsW: (width - 2 * 116 - 3 * spacing) / 2
        Chips { id: frontColumn; width: strip.chipsW; home: "front"; title: editor.sheets[3]; list: editor.host.front }
        Thumb {
            title: editor.sheets[2]; picture: editor.found
            empty: editor.host.net.on ? I18n.tr("Not found") : I18n.tr("Depth is off")
            HitArea { anchors.fill: parent; pointing: true; name: I18n.tr("Depth"); onClicked: { editor.host.opened = ""; editor.tab = "depth" } }
        }
        Chips { id: backColumn; width: strip.chipsW; home: "behind"; title: editor.sheets[1]; list: editor.host.back }
        Thumb { title: editor.sheets[0]; picture: editor.host.picture ? "file://" + editor.host.picture : "" }
    }

    // ---- the panel
    Surface {
        material: "menu"
        id: side
        readonly property bool removing: editor.host.landing !== null && editor.host.landing.layer === "remove"
        x: editor.host.areaRight - Theme.s3 - width + (1 - editor.host.shrink) * Theme.s5
        y: editor.host.areaTop + Theme.s3
        z: 6
        width: editor.host.sideW; height: editor.host.areaBottom - editor.host.areaTop - 2 * Theme.s3
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }

        // ---- the settings of one widget
        Item {
            id: settings
            readonly property int at: editor.host.opened ? editor.host.indexOf(editor.host.opened) : -1
            visible: editor.host.opened !== ""
            anchors { fill: parent; margins: 12 }
            TextButton { id: back; text: "‹ " + I18n.tr("Widgets"); onClicked: { editor.tab = "widgets"; editor.host.opened = "" } }
            Label {
                anchors { left: back.right; leftMargin: Theme.s3; right: parent.right; verticalCenter: back.verticalCenter }
                horizontalAlignment: Text.AlignRight
                font.pixelSize: Theme.fRow; font.weight: Font.DemiBold
                text: { const all = editor.host.front.concat(editor.host.back), e = all.find(o => o.uid === editor.host.opened); return e ? editor.host.nameOf(e.kind) : "" }
            }
            Item { id: slot; anchors { left: parent.left; right: parent.right; top: back.bottom; topMargin: 12; bottom: parent.bottom } }
        }

        Segmented {
            id: tabs
            visible: !settings.visible
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
            options: [{ id: "widgets", text: I18n.tr("Widgets") }, { id: "depth", text: I18n.tr("Depth") }, { id: "presets", text: I18n.tr("Presets") }]
            current: editor.tab
            onPicked: id => { editor.tab = id; pages.contentY = 0 }
        }
        Flickable {
            id: pages
            visible: !settings.visible
            anchors { left: parent.left; right: parent.right; top: tabs.bottom; bottom: parent.bottom; margins: 12 }
            contentHeight: editor.tab === "widgets" ? list.height : editor.tab === "depth" ? depth.height : presets.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: list
                visible: editor.tab === "widgets"
                width: pages.width
                spacing: Theme.s2
                readonly property string wanted: search.text.trim().toLowerCase()
                Note { width: parent.width; text: I18n.tr("Drag a widget onto the desktop, or click to add it. Drag one back here to remove it.") }
                Note { width: parent.width; text: I18n.tr("Widgets stick to the edges of the screen and of each other; hold Alt to place one freely. Tab takes the next widget, the arrows move it, Enter opens its settings.") }
                Field { id: search; width: parent.width; height: Theme.ctlH + 4; placeholder: I18n.tr("Search") }

                SectionLabel { visible: here.count > 0; text: I18n.tr("On the desktop"); note: String(here.count) }
                Repeater {
                    id: here
                    model: editor.host.front.map(e => ({ uid: e.uid, kind: e.kind, layer: 3 })).concat(editor.host.back.map(e => ({ uid: e.uid, kind: e.kind, layer: 1 })))
                    Cut {
                        id: row
                        required property var modelData
                        readonly property bool picked: editor.host.selected === modelData.uid
                        width: list.width; height: Theme.rowH; size: Theme.rCtl
                        readonly property var look: picked ? Style.tile.on : rowArea.hovered ? Style.tile.hover : Style.tile
                        fill: look.fill
                        line: look.line; lineWidth: look.line_width
                        HitArea {
                            id: rowArea
                            anchors.fill: parent
                            pointing: false
                            name: editor.host.nameOf(row.modelData.kind)
                            onClicked: { editor.host.selected = row.modelData.uid; editor.host.forceActiveFocus() }      // the arrows move it now
                        }
                        Column {
                            anchors { left: parent.left; leftMargin: 12; right: acts.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                            Label { width: parent.width; text: editor.host.nameOf(row.modelData.kind) }
                            Note { width: parent.width; text: editor.sheets[row.modelData.layer]; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                        }
                        Row {
                            id: acts
                            anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                            spacing: 4
                            GlyphButton {
                                visible: editor.host.hasOptions(row.modelData.kind); icon: "document-properties"; tip: I18n.tr("Settings")
                                onClicked: { editor.host.selected = row.modelData.uid; editor.host.opened = row.modelData.uid }
                            }
                            GlyphButton { icon: "window-close"; tip: I18n.tr("Remove widget"); onClicked: { const uid = row.modelData.uid; Qt.callLater(() => editor.host.remove(editor.host.indexOf(uid))) } }
                        }
                    }
                }

                SectionLabel { text: I18n.tr("Add") }
                Grid {
                    id: tiles
                    columns: 2; spacing: Theme.s2
                    Repeater {
                        model: Object.keys(editor.host.installed).sort()
                        Cut {
                            id: card
                            required property string modelData
                            readonly property string name: editor.host.nameOf(modelData)
                            visible: list.wanted === "" || name.toLowerCase().includes(list.wanted) || modelData.toLowerCase().includes(list.wanted)
                            width: (list.width - tiles.spacing) / 2; height: 124
                            size: Theme.radius * Style.tile.radius
                            fill: ma.pressed ? Style.tile.press.fill : ma.containsMouse ? Style.tile.hover.fill : Theme.well
                            Glide { on: ma.containsMouse }
                            line: activeFocus ? Style.tile.on.line : ma.containsMouse ? Theme.faint : Style.tile.line
                            lineWidth: activeFocus ? Style.tile.on.line_width : Style.tile.line_width
                            Item {
                                id: shown
                                anchors { left: parent.left; right: parent.right; top: parent.top; bottom: title.top; margins: 8 }
                                clip: true
                                Loader {
                                    id: preview
                                    anchors.centerIn: parent
                                    readonly property int cols: item && item.cols || 10
                                    readonly property int rows: item && item.rows || 4
                                    // live, but not all in the frame that opens the editor
                                    asynchronous: true
                                    source: editor.host.installed[card.modelData].url
                                    width: cols * editor.host.cell; height: rows * editor.host.cell
                                    scale: Math.min(1, shown.width / width, shown.height / height)
                                }
                            }
                            Label { id: title; anchors { bottom: parent.bottom; left: parent.left; right: parent.right; margins: 8 } horizontalAlignment: Text.AlignHCenter; text: card.name }
                            activeFocusOnTab: visible
                            Accessible.role: Accessible.Button
                            Accessible.name: name
                            Accessible.onPressAction: ma.add()
                            Keys.onReturnPressed: ma.add()
                            Keys.onEnterPressed: ma.add()
                            Keys.onSpacePressed: ma.add()
                            MouseArea {
                                id: ma
                                function add() { editor.host.add(what.kind, what.cols, what.rows, what.front) }
                                anchors.fill: parent
                                hoverEnabled: true; preventStealing: true
                                property point from
                                property bool moved: false
                                readonly property var what: ({ uid: "", kind: card.modelData, cols: preview.cols, rows: preview.rows, front: !!(preview.item && preview.item.front) })
                                onPressed: m => { from = Qt.point(m.x, m.y); moved = false }
                                onPositionChanged: m => {
                                    if (!pressed || !moved && Math.hypot(m.x - from.x, m.y - from.y) <= 6) return
                                    moved = true
                                    editor.host.carry(what, mapToItem(null, m.x, m.y))
                                }
                                onReleased: if (moved) editor.host.letGo()
                                onCanceled: { editor.host.landing = null; editor.host.letGo() }
                                onClicked: if (!moved) add()
                            }
                        }
                    }
                }
            }
            EditorDepth { id: depth; host: editor.host; visible: editor.tab === "depth"; width: pages.width }
            EditorPresets { id: presets; host: editor.host; visible: editor.tab === "presets"; width: pages.width }
        }

        // a widget is held over the panel
        Cut {
            anchors.fill: parent
            visible: opacity > 0
            opacity: side.removing ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Anim.fast } }
            fill: Qt.rgba(Theme.sheet.r, Theme.sheet.g, Theme.sheet.b, 0.92); line: Theme.red; lineWidth: 2
            Column {
                anchors.centerIn: parent; spacing: Theme.s2
                Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "user-trash"; size: 28; color: Theme.redBright }
                Label { text: I18n.tr("Let go to remove"); font.pixelSize: Theme.fRow }
            }
        }
    }

    // ---- the widget in the hand
    Cut {
        readonly property var hand: editor.host.hand
        visible: hand !== null
        x: hand ? hand.x + 12 : 0; y: hand ? hand.y + 12 : 0; z: 20
        width: handName.implicitWidth + 24; height: Theme.ctlH + 4; size: Theme.rCtl
        fill: Style.tile.on.fill; line: Style.tile.on.line; lineWidth: Style.tile.on.line_width
        Label { id: handName; anchors.centerIn: parent; text: parent.hand ? editor.host.nameOf(parent.hand.kind) : "" }
    }
}
