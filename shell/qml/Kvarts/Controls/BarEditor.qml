import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// Edits a panel in place: its parts are dragged along the bar, pulled off it to remove them and brought from a card
// beside it; programs of the window list and tray icons are hidden there. It draws in a window of its own over the panel
// and the card: the panel's window keeps its size, a resized one jumps on screen for a moment.
//     BarEditor {
//         id: editor
//         bar: win; item: bar; repeater: rep                   // the window, the visible bar, the Repeater of its parts
//         slot: win.slot; vertical: win.vertical; pos: win.pos
//         saved: win.parts                                     // the order from the settings; `|` and `spacer` may repeat
//         standard: ["menu", "tasks", …]                       // the order "Default" brings back
//         names: ({ clock: { name: "Clock", icon: "…" } })     // the panel's own parts; packages bring their names along
//         onChanged: list => Config.set("panels.my.layout", list.join(","), win.screen)
//     }
// The panel's side of it:
//   - `rep.model: editor.model` (role `key`); it is changed in the smallest steps, so parts are not built anew;
//   - every part has `transform: Translate { x: … editor.shiftOf(index) }`, and `opacity: editor.opacityOf(index)`;
//   - `editor.grow` goes 0 → 1 when the editor opens and back when it closes. While it is above 0 every part is visible,
//     one with nothing to show at least `editor.standIn * editor.grow` long; the bar follows without a glide of its own;
//   - its bar is `editor.widen` longer than its parts;
//   - `readonly property bool editable: true` on the window puts "Edit taskbar" into BarMenu and TaskMenu.
Item {
    id: root
    required property var bar
    required property Item item
    required property Repeater repeater
    property int slot: 40
    property bool vertical: false
    property string pos: "bottom"
    property var saved: []
    property var standard: []
    property var names: ({})
    signal changed(var list)

    // ---- open or not: one editor at a time, a popup of the shell like the launcher
    readonly property bool asked: Shell.isOpen("panel_editor")
    property bool active: false
    property bool fresh: false            // just opened: takes the keyboard, later only keeps it while it is used
    // the window stays until everything has gone back
    readonly property bool showing: active || grow > 0 || cardFx.active
    property bool ready: false            // it has drawn a frame: a motion started before that would be half over when seen
    property real grow: active && ready ? 1 : 0
    Behavior on grow { enabled: Anim.on; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    onAskedChanged: {
        const s = root.bar.screen
        // no screen named and none under the pointer: every bar would be as good, so the first one
        const to = Shell.editorScreen || Shell.output || Windows.pointerOutput
        active = asked && !!s && (to === "" || to === s.name)
    }
    onActiveChanged: {
        drop(); over = -1
        if (active) { selected = -1; history = []; fresh = true; freshT.restart(); stage.forceActiveFocus() }
        else { fresh = false; if (!echo.running) arrange(saved) }
    }
    onShowingChanged: if (!showing) { ready = false; selected = -1 }
    Timer { interval: 500; running: root.active && !root.ready; onTriggered: root.ready = true }
    Timer { id: freshT; interval: 400; onTriggered: root.fresh = false }
    function close() { Shell.close("panel_editor") }

    readonly property int gap: 8
    readonly property int standIn: Math.max(32, Math.round(slot * 0.8))
    readonly property int cardWidth: 520

    // ---- the order: from the settings, and at once what is done here
    readonly property ListModel model: ListModel {}
    property var order: []
    function repeats(key) { return key === "|" || key === "spacer" }
    function arrange(list) {
        order = list.slice()
        const m = model
        for (let i = 0; i < list.length; i++) {
            if (i < m.count && m.get(i).key === list[i]) continue
            let j = -1
            for (let k = i + 1; k < m.count; k++) if (m.get(k).key === list[i]) { j = k; break }
            if (j >= 0) m.move(j, i, 1); else m.insert(i, { key: list[i] })
        }
        while (m.count > list.length) m.remove(m.count - 1)
    }
    readonly property string savedText: saved.join(",")
    onSavedTextChanged: if (!echo.running) arrange(saved)
    Component.onCompleted: arrange(saved)
    // what comes back from the settings right after a change may still be the one before it
    Timer { id: echo; interval: 600; onTriggered: root.arrange(root.saved) }

    // ---- changes, each can be undone
    property var history: []
    function remember() {
        history = history.concat([{ order: order.slice(), apps: Windows.barHidden.slice(), arrow: Tray.arrowNames.join(","), gone: Tray.goneNames.join(",") }])
    }
    function apply(list) { echo.restart(); arrange(list); changed(list) }
    function change(list) {
        if (list.join(",") === order.join(",")) return
        remember(); apply(list)
    }
    function undo() {
        if (!history.length) return
        const h = history[history.length - 1]
        history = history.slice(0, -1)
        selected = -1
        if (h.order.join(",") !== order.join(",")) apply(h.order)
        if (h.apps.join() !== Windows.barHidden.join()) Config.set("taskbar.hidden_apps", h.apps)
        if (h.arrow !== Tray.arrowNames.join(",")) Config.set("panel-parts.tray.hidden", h.arrow)
        if (h.gone !== Tray.goneNames.join(",")) Config.set("panel-parts.tray.gone", h.gone)
    }
    function move(from, to) {
        if (from < 0 || to < 0 || to >= order.length || from === to) return
        const l = order.slice(), k = l.splice(from, 1)[0]
        l.splice(to, 0, k)
        change(l); selected = to
    }
    function insert(key, at) { const l = order.slice(); l.splice(at, 0, key); change(l); selected = at }
    function remove(i) {
        if (i < 0 || i >= order.length) return
        const l = order.slice(); l.splice(i, 1)
        selected = -1; change(l)
    }

    // ---- what a part is called
    readonly property var cards: Config.get("part_cards", ({}))
    function info(key) {
        if (key === "|") return { name: I18n.trc("dock parts", "Divider"), icon: "" }
        if (key === "spacer") return { name: I18n.trc("dock parts", "Spacer"), icon: "" }
        return names[key] || cards[key] || { name: key, icon: "" }
    }

    // ---- where the parts are, in this item's coordinates and along the bar
    property int selected: -1
    property int over: -1
    function start(i) {
        const p = repeater.itemAt(i)
        if (!p || !p.parent) return 0
        return vertical ? item.y + p.parent.y + p.y : item.x + p.parent.x + p.x
    }
    function len(i) { const p = repeater.itemAt(i); return p ? (vertical ? p.height : p.width) : 0 }
    function indexAt(along) {
        for (let i = 0; i < model.count; i++) if (along >= start(i) && along < start(i) + len(i)) return i
        return -1
    }
    function onBar(x, y) { return vertical ? x > item.x - gap && x < item.x + item.width + gap : y > item.y - gap && y < item.y + item.height + gap }

    // ---- dragging: a part of the bar (`from` >= 0) or a new one from the card (`fresh key`)
    property string dragKey: ""
    property int dragFrom: -1
    property int dropAt: -1               // its place in the list, itself taken out; -1: not on the bar
    property real dragBy: 0               // how far the part has gone along the bar
    property real px: 0
    property real py: 0
    readonly property bool dragging: dragKey !== ""
    // how much longer the bar is while a new part is held over it
    readonly property int widen: dragging && dragFrom < 0 && dropAt >= 0 ? standIn : 0
    readonly property bool leaving: dragging && dropAt < 0
    function lift(key, from) { settle.stop(); dragBy = 0; dragFrom = from; dragKey = key; dropAt = from; selected = -1; over = -1 }
    function carry(x, y, by) {
        px = x; py = y
        if (!onBar(x, y)) { dropAt = -1; return }
        const along = vertical ? y : x
        let at = 0
        if (dragFrom < 0) {
            for (let i = 0; i < model.count; i++) if (start(i) + len(i) / 2 < along) at = i + 1
        } else {
            dragBy = by
            const a = start(dragFrom) + by, b = a + len(dragFrom)
            at = dragFrom
            for (let i = 0; i < model.count; i++) {
                const mid = start(i) + len(i) / 2
                if (i > dragFrom && b > mid) at++
                if (i < dragFrom && a < mid) at--
            }
        }
        dropAt = at
    }
    // the part goes the rest of the way into its place, and only then the order changes: nothing jumps
    function release() {
        if (!dragging) return
        if (dragFrom < 0 || dropAt < 0) { commit(); return }
        let to = 0
        for (let i = dragFrom + 1; i <= dropAt; i++) to += len(i)
        for (let i = dropAt; i < dragFrom; i++) to -= len(i)
        settle.to = to
        settle.restart()
    }
    NumberAnimation { id: settle; target: root; property: "dragBy"; duration: Anim.ms(120); easing.type: Easing.OutCubic; onFinished: root.commit() }
    function commit() {
        const key = dragKey, from = dragFrom, at = dropAt
        drop()
        if (from < 0) { if (at >= 0) insert(key, at) }
        else if (at < 0) remove(from)
        else { move(from, at); selected = at }
    }
    function drop() { settle.stop(); dragKey = ""; dragFrom = -1; dropAt = -1; dragBy = 0 }
    // the neighbours step aside
    function shiftOf(i) {
        if (!dragging) return 0
        if (dragFrom < 0) return dropAt < 0 ? 0 : (i >= dropAt ? 1 : -1) * standIn / 2
        if (i === dragFrom) return dragBy
        const l = len(dragFrom)
        if (dropAt < 0) return (i > dragFrom ? -1 : 1) * l / 2
        return i > dragFrom && i <= dropAt ? -l : i < dragFrom && i >= dropAt ? l : 0
    }
    function opacityOf(i) { return leaving && i === dragFrom ? 0 : 1 }

    PanelWindow {
        id: overlay
        screen: root.bar.screen
        visible: root.showing
        anchors { left: true; right: true; top: true; bottom: true }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "on-screen-display"      // an unknown name is animated as a window, "utility" is kept out of screenshots, snow lies on a "dock"
        WlrLayershell.keyboardFocus: !root.active ? WlrKeyboardFocus.None : root.fresh ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand
        // only the bar and the card take the pointer
        mask: Region {
            item: root.active ? ground : null
            Region { item: root.active ? cardBox : null }
        }
        Connections {
            target: root.active && !root.ready ? stage.Window.window : null
            function onFrameSwapped() { if (overlay.width > 1 && cardBox.tall > 0) root.ready = true }
        }
        // lies exactly where the panel's window is, so both count alike
        FocusScope {
            id: stage
            width: root.bar.width; height: root.bar.height
            x: root.pos === "right" ? overlay.width - width : 0
            y: root.pos === "bottom" ? overlay.height - height : 0
            focus: true
            Keys.onPressed: e => {
                if (!root.active) return
                const step = e.key === Qt.Key_Right || e.key === Qt.Key_Down ? 1 : e.key === Qt.Key_Left || e.key === Qt.Key_Up ? -1 : 0
                if (e.key === Qt.Key_Escape) { if (root.dragging) root.drop(); else if (root.selected >= 0) root.selected = -1; else root.close() }
                else if (step && (e.modifiers & Qt.ShiftModifier)) root.move(root.selected, root.selected + step)
                else if (step) root.selected = Math.max(0, Math.min(root.order.length - 1, root.selected + step))
                else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) root.remove(root.selected)
                else if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier)) root.undo()
                else return
                e.accepted = true
            }

            // ---- over the bar: takes the pointer instead of the parts
            MouseArea {
                id: ground
                visible: root.active
                x: root.item.x; y: root.item.y; width: root.item.width; height: root.item.height
                hoverEnabled: true; preventStealing: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: root.dragging ? Qt.ClosedHandCursor : root.over >= 0 ? Qt.OpenHandCursor : Qt.ArrowCursor
                property int held: -1
                property real x0: 0
                property real y0: 0
                onWheel: w => w.accepted = true
                onExited: root.over = -1
                onPressed: m => {
                    stage.forceActiveFocus()
                    x0 = x + m.x; y0 = y + m.y
                    held = settle.running ? -1 : root.indexAt(root.vertical ? y0 : x0)
                }
                onPositionChanged: m => {
                    const at = mapToItem(stage, m.x, m.y)
                    if (!pressed) { root.over = root.indexAt(root.vertical ? at.y : at.x); return }
                    if (held < 0 || !(pressedButtons & Qt.LeftButton)) return
                    if (!root.dragging) {
                        if (Math.abs(at.x - x0) + Math.abs(at.y - y0) < 8) return
                        root.lift(root.order[held], held)
                    }
                    root.carry(at.x, at.y, root.vertical ? at.y - y0 : at.x - x0)
                }
                onReleased: {
                    if (root.dragging) root.release()
                    else root.selected = held === root.selected ? -1 : held
                    held = -1
                }
                onCanceled: { held = -1; root.drop() }
            }

            // a frame around every part, and a sign in those that have nothing to show now
            Repeater {
                model: root.showing ? root.model : null
                Item {
                    id: mark
                    required property string key
                    required property int index
                    readonly property Item part: { root.repeater.count; return root.repeater.itemAt(index) }
                    readonly property bool blank: !!part && part.standsIn === true
                    readonly property real at: root.start(index) + root.shiftOf(index)
                    readonly property real along: root.len(index)
                    x: root.vertical ? root.item.x : at; y: root.vertical ? at : root.item.y
                    width: root.vertical ? root.item.width : along; height: root.vertical ? along : root.item.height
                    z: root.dragFrom === index ? 2 : 0
                    opacity: root.opacityOf(index) * root.grow
                    Behavior on x { enabled: root.dragging && root.dragFrom !== mark.index; NumberAnimation { duration: Anim.ms(150); easing.type: Easing.OutCubic } }
                    Behavior on y { enabled: root.dragging && root.dragFrom !== mark.index; NumberAnimation { duration: Anim.ms(150); easing.type: Easing.OutCubic } }
                    Cut {
                        anchors.fill: parent; anchors.margins: 1
                        size: Theme.rTag; fill: "transparent"
                        readonly property bool chosen: root.selected === mark.index || root.dragFrom === mark.index
                        line: chosen ? Theme.accent : !root.dragging && root.over === mark.index ? Theme.dim : Theme.line
                        lineWidth: chosen ? 2 : Theme.border
                    }
                    Icon {
                        visible: mark.blank && name !== ""
                        anchors.centerIn: parent; size: 16; color: Theme.faint; name: root.info(mark.key).icon
                    }
                    // a spacer: a line from end to end
                    Rectangle {
                        visible: mark.key === "spacer"
                        anchors.centerIn: parent; color: Theme.dim
                        width: root.vertical ? 1 : parent.width - 12; height: root.vertical ? parent.height - 12 : 1
                    }
                }
            }

            // ---- the card
            Item {
                id: cardBox
                readonly property real most: Math.max(0, root.vertical ? stage.height - 2 * root.gap : overlay.height - root.slot - Theme.s5 * 3)
                property real tall: 0              // it grows with what it holds, but never shrinks under the pointer
                readonly property real want: cardL.item ? Math.min(most, cardL.item.wanted) : 0
                onWantChanged: tall = want > 0 ? Math.max(tall, want) : 0
                width: Math.min(root.cardWidth, root.vertical ? overlay.width / 2 : stage.width - 2 * root.gap)
                height: Math.min(most, tall)
                Behavior on height { enabled: Anim.on && root.active && cardFx.p === 1; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
                x: !root.vertical ? Math.round((stage.width - width) / 2) : root.pos === "left" ? root.item.x + root.item.width + root.gap : root.item.x - root.gap - width
                y: root.vertical ? Math.round((stage.height - height) / 2) : root.pos === "top" ? root.item.y + root.item.height + root.gap : root.item.y - root.gap - height
                Loader { id: cardL; anchors.fill: parent; active: root.showing; sourceComponent: cardC }
                Fx { id: cardFx; target: cardL; shown: root.active && root.ready && cardBox.tall > 0; event: "popup"; edge: root.pos }
            }

            // what is being dragged, once it is off the bar
            Surface {
                visible: root.leaving || root.dragging && root.dragFrom < 0
                x: root.px - width / 2; y: root.py - height / 2; z: 5
                width: ghost.implicitWidth + 24; height: Theme.itemH; radius: Theme.radius * Style.button.radius; color: Style.button.hover.fill; border.color: Style.button.hover.line
                Row {
                    id: ghost
                    anchors.centerIn: parent; spacing: 8
                    Icon { visible: name !== ""; size: 16; color: Theme.inkBright; name: root.dragging ? root.info(root.dragKey).icon : "" }
                    Text { text: root.dragging ? root.info(root.dragKey).name : ""; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                    Tag { visible: root.leaving && root.dragFrom >= 0; danger: true; text: I18n.tr("Remove") }
                }
            }
        }
    }

    // something to pick up or click: a sign, a name, and whether it is off
    component Chip: Surface {
        id: chip
        property string text: ""
        property string icon: ""
        property string app: ""
        property string sign: ""           // at the far end
        property bool off: false
        property string dragsAs: ""        // the part it brings to the bar when dragged
        signal clicked()
        width: Math.min(line.implicitWidth + 20, parent ? parent.width : 1000)
        readonly property var look: cm.pressed ? Style.button.press : cm.containsMouse ? Style.button.hover : Style.button
        height: Theme.itemH; radius: Theme.radius * Style.button.radius
        color: look.fill; border.color: look.line
        activeFocusOnTab: true
        Keys.onSpacePressed: clicked()
        Keys.onReturnPressed: clicked()
        Row {
            id: line
            anchors.centerIn: parent; spacing: 8
            AppIcon { visible: chip.app !== ""; app: chip.app; size: 18; opacity: chip.off ? 0.4 : 1; anchors.verticalCenter: parent.verticalCenter }
            Icon { visible: chip.icon !== ""; name: chip.icon; size: 16; color: Theme.ink; anchors.verticalCenter: parent.verticalCenter }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 180); elide: Text.ElideRight; textFormat: Text.PlainText
                text: chip.text; color: chip.off ? Theme.faint : Theme.inkBright
                font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            Icon { visible: chip.sign !== ""; name: chip.sign; size: 14; color: chip.off ? Theme.faint : Theme.ink; anchors.verticalCenter: parent.verticalCenter }
        }
        Corners { shown: chip.activeFocus }
        Press { down: cm.pressed && !root.dragging }
        MouseArea {
            id: cm
            anchors.fill: parent; hoverEnabled: true
            preventStealing: chip.dragsAs !== ""
            property real x0: 0
            property real y0: 0
            property bool moved: false
            onPressed: m => { x0 = m.x; y0 = m.y; moved = false }
            onPositionChanged: m => {
                if (!pressed || chip.dragsAs === "") return
                if (!moved) {
                    if (Math.abs(m.x - x0) + Math.abs(m.y - y0) < 8) return
                    moved = true
                    root.lift(chip.dragsAs, -1)
                }
                const at = mapToItem(stage, m.x, m.y)
                if (root.dragging) root.carry(at.x, at.y, 0)
            }
            onReleased: if (moved) root.release()
            onCanceled: root.drop()
            onClicked: if (!moved) chip.clicked()
        }
    }

    Component {
        id: cardC
        MenuPane {
            readonly property real wanted: body ? body.implicitHeight + Theme.headH + 24 : 0
            title: I18n.tr("Taskbar editor")
            actions: Component {
                Row {
                    spacing: 8
                    GlyphButton { icon: "edit-undo"; tip: I18n.tr("Undo"); enabled: root.history.length > 0; onClicked: root.undo() }
                    TextButton { text: I18n.tr("Default"); enabled: root.standard.length > 0; onClicked: { root.selected = -1; root.change(root.standard) } }
                    TextButton { on: true; text: I18n.tr("Done"); onClicked: root.close() }
                }
            }
            content: Component {
                Column {
                    id: col
                    spacing: 8
                    width: parent ? parent.width : 0
                    // the chosen part; as tall without one
                    Item {
                        width: col.width; height: 40
                        readonly property bool any: root.selected >= 0 && root.selected < root.order.length
                        Text {
                            anchors { left: parent.left; leftMargin: 8; right: acts.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                            wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                            text: parent.any ? root.info(root.order[root.selected]).name
                                             : I18n.tr("Drag the parts along the panel. Pull one off to remove it.")
                            color: parent.any ? Theme.inkBright : Theme.dim
                            font.family: Theme.fontUi; font.pixelSize: parent.any ? Theme.fRow : Theme.fBody
                        }
                        Row {
                            id: acts
                            visible: parent.any
                            width: visible ? implicitWidth : 0
                            anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                            spacing: 8
                            GlyphButton { icon: root.vertical ? "pan-up" : "pan-start"; tip: root.vertical ? I18n.tr("Move up") : I18n.tr("Move left"); enabled: root.selected > 0; onClicked: root.move(root.selected, root.selected - 1) }
                            GlyphButton { icon: root.vertical ? "pan-down" : "pan-end"; tip: root.vertical ? I18n.tr("Move down") : I18n.tr("Move right"); enabled: root.selected < root.order.length - 1; onClicked: root.move(root.selected, root.selected + 1) }
                            TextButton { text: I18n.tr("Remove"); onClicked: root.remove(root.selected) }
                        }
                    }
                    SectionLabel { text: I18n.tr("Add to the panel") }
                    Flow {
                        width: col.width; spacing: 8
                        Repeater {
                            // as text: the list is built anew only when it is another one
                            readonly property string missing: Object.keys(root.names).concat(Object.keys(root.cards))
                                .filter((k, i, all) => all.indexOf(k) === i && !root.repeats(k) && !root.order.includes(k)).concat(["|", "spacer"]).join("\n")
                            model: missing.split("\n")
                            Chip {
                                required property string modelData
                                text: root.info(modelData).name; icon: root.info(modelData).icon; dragsAs: modelData
                                onClicked: root.insert(modelData, root.selected >= 0 ? root.selected + 1 : root.order.length)
                            }
                        }
                    }
                    SectionLabel { visible: root.order.includes("tasks"); text: I18n.tr("Programs"); note: Windows.barHidden.length ? I18n.tr("Hidden: {n}", { n: Windows.barHidden.length }) : "" }
                    Flow {
                        visible: root.order.includes("tasks")
                        width: col.width; spacing: 8
                        Repeater {
                            readonly property string apps: {
                                const l = Windows.allGroups.map(g => g.app)
                                for (const a of Windows.barHidden) if (!l.some(x => Windows._same(x, a))) l.push(a)
                                return l.join("\n")
                            }
                            model: apps ? apps.split("\n") : []
                            Chip {
                                required property string modelData
                                app: modelData; text: Windows.programName(modelData)
                                off: Windows.barHides(modelData); sign: off ? "view-hidden" : "view-preview"
                                onClicked: { root.remember(); Windows.hideFromBar(modelData, !off) }
                            }
                        }
                    }
                    SectionLabel { visible: trays.visible; text: I18n.tr("Tray icons") }
                    Column {
                        id: trays
                        visible: root.order.includes("tray") && names !== ""
                        width: col.width; spacing: 4
                        // those running now, and those put away whose programs do not run
                        readonly property string names: {
                            const l = Tray.items.values.map(i => Tray.nameOf(i))
                            for (const n of Tray.putAway) if (!Tray.items.values.some(i => Tray._is(i, n))) l.push(n)
                            return l.filter((n, i) => n !== "" && l.indexOf(n) === i).join("\n")
                        }
                        Repeater {
                            model: trays.names ? trays.names.split("\n") : []
                            Item {
                                id: tr
                                required property string modelData
                                readonly property var live: Tray.items.values.find(i => Tray.nameOf(i) === modelData) || null
                                width: trays.width; height: 38
                                Image { x: 8; anchors.verticalCenter: parent.verticalCenter; width: 18; height: 18; sourceSize: Qt.size(36, 36); smooth: true; mipmap: true; source: tr.live ? tr.live.icon : "" }
                                Text {
                                    anchors { left: parent.left; leftMargin: 36; right: where.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                    elide: Text.ElideRight; textFormat: Text.PlainText
                                    text: tr.live ? tr.live.title || tr.live.tooltipTitle || tr.modelData : tr.modelData
                                    color: tr.live ? Theme.inkBright : Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                                }
                                Segmented {
                                    id: where
                                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                    width: Math.min(300, trays.width * 0.6)
                                    options: [{ id: "bar", text: I18n.tr("On the panel") }, { id: "arrow", text: I18n.tr("Behind the arrow") }, { id: "gone", text: I18n.trc("tray icon", "Hidden") }]
                                    current: Tray.place(tr.live || tr.modelData)
                                    onPicked: id => { if (id === current) return; root.remember(); Tray.setPlace(tr.live || tr.modelData, id) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
