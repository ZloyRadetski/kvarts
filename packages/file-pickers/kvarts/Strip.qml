import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The strip over the files, in three groups: where one was (back, forward, up), where one is (the path), and what is seen of
// it (the search, the views, the menu with everything else). The search is a button until it is wanted: the room goes to
// the path. `extras` are the buttons a person put here through that menu.
//
// The path: a name goes to that folder, the arrow after it lists the folders inside, "…" stands for the middle of a long
// way. A click on the empty rest of the line, or Ctrl+L, lets one type the path; the last name opens a menu of its own.
Item {
    id: root
    required property var picker
    required property Words say
    required property var crumbs                     // [{ name, path }]
    property var extras: []                          // [{ id, icon, tip, shortcut, chosen, enabled }]
    property bool pathEdit: false
    property bool columnsFit: true
    readonly property bool typing: pathField.inputFocus || filter.inputFocus
    readonly property bool finding: filter.inputFocus
    readonly property bool roomy: !picker.paneSplit && width > 620
    readonly property bool tight: width < 440        // the name of the folder is worth more than the switch of the views
    signal leave()                                   // the keys go back to the files
    signal extraPressed(string id)
    signal moreRequested(real gx, real gy)
    signal insideRequested(string dir, real gx, real gy)     // the folders inside `dir`
    signal hiddenRequested(var crumbs, real gx, real gy)     // the names behind "…"
    signal hereRequested(real gx, real gy)                   // the folder one is in
    height: Theme.headH

    function editPath() {
        pathEdit = true
        pathField.text = picker.isList ? "" : picker.dir
        pathField.focusNow()
        pathField.selectAll()
    }
    function editFilter() { filter.focusNow(); filter.selectAll() }
    function clearFilter() { debounce.stop(); filter.text = "" }
    function under(it) { return it.mapToItem(null, 0, it.height + 2) }

    // what the field says is what the model looks for: a step back in the history brings the old search along
    function follow() { if (!debounce.running && filter.text !== picker.query) filter.text = picker.query }
    onPickerChanged: { debounce.stop(); follow() }
    Component.onCompleted: follow()
    Timer { id: debounce; interval: 220; onTriggered: root.picker.setQuery(filter.text) }
    Connections {
        target: root.picker
        function onQueryChanged() { root.follow() }
        function onDirChanged() { debounce.stop(); root.follow() }
    }

    Row {
        id: nav
        anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
        spacing: 2
        GlyphButton { quiet: true; icon: "pan-start"; tip: I18n.tr("Back"); shortcut: "Alt+←"; enabled: root.picker.historyBack; onClicked: root.picker.goBack() }
        GlyphButton { quiet: true; icon: "pan-end"; tip: I18n.tr("Forward"); shortcut: "Alt+→"; enabled: root.picker.historyForward; onClicked: root.picker.goForward() }
        GlyphButton { quiet: true; icon: "pan-up"; tip: I18n.tr("To the folder above"); shortcut: "Alt+↑"; enabled: root.picker.canGoUp; onClicked: root.picker.goUp() }
    }

    // ---- the path ----

    // measured in the heavy weight of the last name, or that name loses its middle
    FontMetrics { id: fm; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold }
    readonly property real arrowW: 24
    function crumbWidth(c) { return Math.min(220 * Theme.textScale, Math.ceil(fm.font.pixelSize > 0 ? fm.advanceWidth(c.name) : 0) + 16) + (picker.isList ? 0 : arrowW) }
    // the first name and as many of the last ones as fit; between them "…"
    readonly property int from: {
        const n = crumbs.length
        let room = way.width - 48 - (lock.visible ? 24 : 0)      // some empty line is left to press
        const all = crumbs.reduce((s, c) => s + crumbWidth(c), 0)
        if (n < 3 || all <= room) return 1
        room -= crumbWidth(crumbs[0]) + 32
        let i = n - 1
        room -= crumbWidth(crumbs[i])
        while (i > 1 && room - crumbWidth(crumbs[i - 1]) >= 0) { i -= 1; room -= crumbWidth(crumbs[i]) }
        return i
    }

    component Part: Item {      // a word or a glyph of the path that can be pressed
        id: part
        property string text: ""
        property string icon: ""
        property string tip: ""
        property bool strong: false
        signal clicked()
        height: 28
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: text !== "" ? text : tip
        Accessible.onPressAction: clicked()
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        Keys.onSpacePressed: clicked()
        Cut { anchors.fill: parent; size: Theme.rCtl; fill: ma.pressed ? Style.quiet.press.fill : ma.containsMouse ? Style.quiet.hover.fill : Style.quiet.fill; Glide { on: ma.containsMouse } }
        Text {
            visible: part.text !== ""
            anchors { fill: parent; leftMargin: 7; rightMargin: 7 }
            verticalAlignment: Text.AlignVCenter; elide: Text.ElideMiddle
            text: part.text; textFormat: Text.PlainText
            color: part.strong || ma.containsMouse ? Theme.inkBright : Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: part.strong ? Font.DemiBold : Font.Normal
        }
        Icon { visible: part.icon !== ""; anchors.centerIn: parent; name: part.icon; size: 12; color: ma.containsMouse ? Theme.inkBright : Theme.dim }
        Corners { shown: part.activeFocus }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onPressed: hint.dismiss(); onClicked: part.clicked() }
        Tip { id: hint; item: part; text: part.tip; hovered: ma.containsMouse && part.tip !== "" }
    }
    component Crumb: Row {
        id: crumb
        property var place: null
        property bool last: false
        Part {
            id: word
            width: root.crumbWidth(crumb.place) - (inside.visible ? root.arrowW : 0)
            text: crumb.place.name; strong: crumb.last
            tip: crumb.last && !root.picker.isList ? crumb.place.path : ""
            onClicked: {
                if (!crumb.last) { root.picker.navigate(crumb.place.path, true); return }
                const p = root.under(word)
                root.hereRequested(p.x, p.y)
            }
        }
        Part {
            id: inside
            visible: !root.picker.isList
            width: root.arrowW
            icon: "pan-end"; tip: I18n.tr("Folders in “%1”").arg(crumb.place.name)
            onClicked: { const p = root.under(inside); root.insideRequested(crumb.place.path, p.x, p.y) }
        }
    }

    Item {
        id: way
        visible: !root.pathEdit
        anchors { left: nav.right; leftMargin: 8; right: tools.left; rightMargin: 10; top: parent.top; bottom: parent.bottom }
        clip: true
        MouseArea { id: rest; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.IBeamCursor; onClicked: root.editPath() }
        Row {
            id: names
            anchors.verticalCenter: parent.verticalCenter
            // even the last names alone may be too long for a narrow pane: then their end is seen
            x: Math.min(0, way.width - width - (lock.visible ? 24 : 0))
            Crumb { visible: root.crumbs.length > 0; place: root.crumbs[0] || { name: "", path: "/" }; last: root.crumbs.length === 1 }
            Part {
                id: middle
                visible: root.from > 1
                width: 32
                text: "…"; tip: root.crumbs.slice(1, root.from).map(c => c.name).join(" / ")
                onClicked: { const p = root.under(middle); root.hiddenRequested(root.crumbs.slice(1, root.from), p.x, p.y) }
            }
            Repeater {
                model: root.crumbs.slice(root.from)
                Crumb { required property var modelData; required property int index; place: modelData; last: root.from + index === root.crumbs.length - 1 }
            }
        }
        Icon {      // nothing can be changed here
            id: lock
            visible: root.picker.isManager && root.picker.protectedDir && !root.picker.isTrash && !root.picker.isList
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            name: root.picker.archive !== "" ? "kind-archive" : "object-locked"
            size: 14; color: Theme.gold
            Accessible.role: Accessible.StaticText
            Accessible.name: lockTip.text
            HoverHandler { id: lockHover }
            Tip { id: lockTip; item: lock; hovered: lockHover.hovered
                  text: root.picker.archive !== "" ? I18n.tr("Inside an archive: take files out to change them") : I18n.tr("You may only read this folder") }
        }
    }

    Field {
        id: pathField
        visible: root.pathEdit
        anchors { left: nav.right; leftMargin: 10; right: tools.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
        name: I18n.tr("Path"); placeholder: "/path/to/folder"
        onAccepted: {
            const goal = text
            root.pathEdit = false
            root.picker.navigate(goal, true)
            root.leave()
        }
        onInputFocusChanged: if (!inputFocus) root.pathEdit = false
        Keys.onEscapePressed: { root.pathEdit = false; root.leave() }
        Keys.onTabPressed: event => {
            event.accepted = true
            const base = root.picker.dir === "/" ? "/" : root.picker.dir + "/"
            if (!text.trim().startsWith(base)) return
            const typed = text.trim().slice(base.length).toLowerCase()
            const names = root.picker.entries.filter(e => e.is_dir && e.name.toLowerCase().startsWith(typed)).map(e => e.name)
            if (names.length === 1) text = base + names[0] + "/"
            else if (names.length > 1) {
                let common = names[0]
                for (const n of names) while (!n.toLowerCase().startsWith(common.toLowerCase())) common = common.slice(0, -1)
                if (common.length > typed.length) text = base + common
            }
        }
    }

    // ---- the search, the views, the rest ----

    Row {
        id: tools
        anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
        spacing: 6

        Field {
            id: filter
            // open while it is typed in or something is being looked for
            visible: inputFocus || text !== ""
            anchors.verticalCenter: parent.verticalCenter
            width: root.roomy ? Math.max(160, Math.min(260, root.width * 0.24)) : 150
            icon: "find"; clearable: true
            placeholder: I18n.tr("Search"); name: I18n.tr("Search")
            onEdited: {
                if (text !== "") { debounce.restart(); return }
                debounce.stop()
                root.picker.setQuery("")
            }
            onAccepted: { debounce.stop(); root.picker.setQuery(text); root.leave() }
            Keys.onEscapePressed: { root.clearFilter(); root.picker.endSearch(); root.leave() }
            Keys.onDownPressed: root.leave()
        }
        GlyphButton { visible: !filter.visible; anchors.verticalCenter: parent.verticalCenter; quiet: true; icon: "find"; tip: I18n.tr("Search"); shortcut: "Ctrl+F"; onClicked: root.editFilter() }

        Segmented {
            visible: !root.tight
            anchors.verticalCenter: parent.verticalCenter
            width: 6 + 32 * options.length
            options: [{ id: "grid", icon: "view-grid", tip: I18n.tr("Tiles"), shortcut: "Ctrl+1" }, { id: "list", icon: "view-list-details", tip: I18n.tr("List"), shortcut: "Ctrl+2" }]
                .concat(root.columnsFit ? [{ id: "columns", icon: "columns", tip: I18n.trc("view", "Columns"), shortcut: "Ctrl+3" }] : [])
            current: root.columnsFit || root.picker.viewMode !== "columns" ? root.picker.viewMode : "list"
            onPicked: id => root.picker.setViewMode(id)
        }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Repeater {
                model: root.roomy ? root.extras : []
                GlyphButton {
                    required property var modelData
                    quiet: true; icon: modelData.icon; tip: modelData.tip; shortcut: modelData.shortcut || ""
                    chosen: modelData.chosen === true; enabled: modelData.enabled !== false
                    onClicked: root.extraPressed(modelData.id)
                }
            }
            GlyphButton {
                id: more
                quiet: true; icon: "view-more"; tip: I18n.tr("View and other actions"); shortcut: "F10"
                onClicked: root.openMore()
            }
        }
    }
    function openMore() { const p = more.mapToItem(null, more.width, more.height); root.moreRequested(p.x, p.y) }

    Rectangle {      // a listing takes its time
        visible: root.picker.loading && Anim.on
        anchors.bottom: parent.bottom
        height: 2; width: Math.max(80, parent.width * 0.28)
        color: Style.progress.fill
        NumberAnimation on x { running: root.picker.loading && Anim.on; loops: Animation.Infinite; from: 0; to: root.width * 0.72; duration: Anim.ms(900); easing.type: Easing.InOutQuad }
    }
}
