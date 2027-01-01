import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.Effects
import Qt.labs.folderlistmodel
import Kvarts 1.0

// The launcher: a whole launcher package is `Launcher {}`, with the look below. What it does is a setting
// (packages/launchers/kvarts/settings.toml); one written from nothing: packages/launchers/README.md.
// It opens as a picture with the clock and the search field alone, and grows when there is something to show:
// on typing, on Down (power and the most used programs) or on a filter. The best hit is a large plate, the rest
// stand in two columns. Arrows move in every direction, Enter opens, Esc goes back. Meta+Space / Alt+F1 / the K button.
PanelWindow {
    id: win
    // ---- the look, for the package
    property bool art: true     // the header has a picture, the clock and the line of the day; without them it is the search field alone
    property bool grid: false   // opens at once with a grid of the programs; what is typed is still found as a list
    property bool plain: false  // rows without numbers and hairlines
    readonly property int tiles: grid && mode === "search" && field.text === "" && (filter === "all" || filter === "app") ? Math.min(cards.length, 24) : 0
    readonly property int tileCols: 6
    readonly property int tileH: 112
    visible: Shell.isOpen("launcher") || fx.active
    anchors { top: true; bottom: true; left: true; right: true }
    // stops short of the taskbar, which then takes its own clicks: a click that only closed the launcher would, over a
    // fullscreen window, hide the bar again
    exclusionMode: ExclusionMode.Normal
    readonly property real dimAlpha: {
        const v = Config.get("launchers.kvarts.dim", 55)
        if (typeof v === "boolean") return v ? 0.55 : 0
        return Math.max(0, Math.min(100, Number(v) || 0)) / 100
    }
    color: Theme.scrim(dimAlpha * fx.p)
    // The panel's own layer while it is open: the menus and window previews of the panel then lie above it and take their
    // clicks (KWin puts them under Overlay). It still covers a fullscreen window, which steps back once the launcher has
    // the keyboard. Closing it gives the keyboard back, so it fades out on Overlay, or that window would cut it off.
    WlrLayershell.layer: Shell.isOpen("launcher") ? WlrLayer.Top : WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-launcher"
    WlrLayershell.keyboardFocus: Shell.isOpen("launcher") ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    readonly property int maxResults: Config.get("launchers.kvarts.max_results", 8)
    property string mode: "search"      // search | power | timer | fortnite
    property string filter: "all"
    property bool onChips: false        // the keyboard is on the filter buttons
    property int current: 0
    // the item that is chosen now (a card or a row) and where it stands in the body
    property Item sel: null
    // where an item stands in the body: summed up the parents, so a binding follows every move on the way
    function offset(item, vertical) {
        let v = 0
        for (let p = item; p && p !== body; p = p.parent) v += vertical ? p.y : p.x
        return v
    }
    // only what is on the screen may be chosen: a hidden list keeps its own `on` rows too
    function choose(item) { if (item.visible) sel = item }
    // the pointer chooses only when it really moves: rows that slide or grow under a resting pointer get hover
    // events too, and the keyboard's choice would jump to wherever the pointer happens to lie
    property point pointer: Qt.point(-1, -1)
    function pointerMoved(area, m) {
        const p = area.mapToItem(null, m.x, m.y)
        const first = pointer.x < 0
        const moved = Math.abs(p.x - pointer.x) + Math.abs(p.y - pointer.y) >= 2
        if (first || moved) pointer = p
        return moved && !first
    }
    property bool expanded: false       // Down was pressed: show the list with nothing typed
    // only the header: nothing typed, nothing asked for
    readonly property bool compact: mode === "search" && !expanded && field.text === "" && filter === "all"
    property date now: new Date()

    readonly property var filters: [
        { id: "all", t: I18n.trc("search filter", "ALL") }, { id: "app", t: I18n.trc("search filter", "APPS") },
        { id: "img", t: I18n.trc("search filter", "IMAGES") }, { id: "file", t: I18n.trc("search filter", "FILES") },
        { id: "rec", t: I18n.trc("search filter", "RECENT") },
    ]
    // what the cards show: a sum or a conversion first, then the hits
    readonly property var cards: (Search.answer && filter === "all" ? [{ kind: "answer", a: Search.answer }] : []).concat(Search.hits)

    // two to a row; the ones that open a page stand on the right, where Right has nowhere else to go
    readonly property var powerTiles: [
        { id: "sleep", t: I18n.trc("session menu", "Sleep"), icon: "system-suspend" },
        { id: "timer", t: I18n.tr("Shutdown timer"), icon: "chronometer" },
        { id: "reboot", t: I18n.trc("session menu", "Restart"), icon: "system-reboot" },
        { id: "fortnite", t: I18n.tr("Fortnite"), icon: "applications-games" },
        { id: "poweroff", t: I18n.trc("session menu", "Shut down"), icon: "system-shutdown" },
    ]
    readonly property var presets: [15, 30, 45, 60, 120, 180]
    readonly property real typedSeconds: mode === "timer" ? seconds(field.text) : 0
    // the tiles of the timer page: the presets, then what was typed, then cancel
    readonly property var timerTiles: {
        const v = presets.map(m => ({ t: duration(m * 60), s: m * 60 }))
        v.push({ t: typedSeconds > 0 ? I18n.tr("Shut down at {time}", { time: clock(now.getTime() / 1000 + typedSeconds) })
                                      : I18n.tr("Your time: 45, 1:30, 2h 10m or at 23:00"), s: typedSeconds, wide: true })
        if (Session.poweroffAt > 0) v.push({ t: I18n.tr("Cancel the timer"), s: -1, wide: true })
        return v
    }

    function clock(epoch) { return Qt.formatTime(new Date(epoch * 1000), "HH:mm") }
    function duration(s) {
        const h = Math.floor(s / 3600), m = Math.round(s % 3600 / 60)
        return h === 0 ? I18n.tr("{m} min", { m }) : m === 0 ? I18n.tr("{h} h", { h }) : I18n.tr("{h} h {m} min", { h, m })
    }
    // "45" (minutes), "1:30", "2h 10m" / "2ч 10м", "at 23:00" / "в 23:00"; 0 = not a time
    function seconds(text) {
        const t = text.trim().toLowerCase().replace(",", ".")
        let m = t.match(/^(?:в|at)\s*(\d{1,2})(?:[:.](\d\d))?$/)
        if (m) {
            const h = Number(m[1]), min = Number(m[2] || 0)
            if (h > 23 || min > 59) return 0
            const at = new Date(win.now); at.setHours(h, min, 0, 0)
            if (at <= win.now) at.setDate(at.getDate() + 1)
            return (at - win.now) / 1000
        }
        m = t.match(/^(\d{1,2}):([0-5]\d)$/)
        if (m) return Number(m[1]) * 3600 + Number(m[2]) * 60
        m = t.match(/^(?:(\d+(?:\.\d+)?)\s*(?:h|ч|час[а-я]*))?\s*(?:(\d+)\s*(?:m|м|мин[а-я]*)?)?$/)
        if (!m || !(m[1] || m[2])) return 0
        const s = Number(m[1] || 0) * 3600 + Number(m[2] || 0) * 60
        return s > 0 && s <= 7 * 86400 ? s : 0
    }

    function search() { const programs = grid && field.text === "" && (filter === "all" || filter === "app"); Search.query(field.text, programs ? "app" : filter, programs ? 24 : maxResults + 1) }
    // the Fortnite question starts on Cancel (the second row)
    function show(m) { mode = m; current = m === "fortnite" ? 1 : 0; onChips = false; field.text = ""; if (m === "search") search() }
    function kindName(k) {
        return k === "app" ? I18n.trc("search kind", "APP") : k === "image" ? I18n.trc("search kind", "IMAGE")
             : k === "file" || k === "folder" ? I18n.trc("search kind", "FILE")
             : k === "setting" ? I18n.trc("search kind", "SETTING") : k === "action" ? I18n.trc("search kind", "ACTION") : ""
    }
    // the power actions are called the same here as in the session menu, whatever the search service calls them
    function nameOf(c) {
        if (c.kind !== "action") return c.name
        return c.id === "sleep" ? I18n.trc("session menu", "Sleep") : c.id === "reboot" ? I18n.trc("session menu", "Restart")
             : c.id === "poweroff" ? I18n.trc("session menu", "Shut down") : c.id === "logout" ? I18n.trc("session menu", "Log out") : c.name
    }
    function greeting() {
        const h = now.getHours()
        return h >= 5 && h < 12 ? I18n.tr("Good morning") : h >= 12 && h < 18 ? I18n.tr("Good afternoon")
             : h >= 18 && h < 23 ? I18n.tr("Good evening") : I18n.tr("Good night")
    }
    function close() { Shell.close("launcher") }
    function back() {
        if (mode === "timer" || mode === "fortnite") show("power")
        else if (mode === "power") { expanded = true; show("search") }
        else if (field.text !== "") field.text = ""
        else if (expanded && !grid || filter !== "all") { expanded = false; onChips = false; setFilter("all") }
        else close()
    }
    function setFilter(f) { filter = f; current = 0; search() }

    function act(id) {
        if (opensPage(id)) { show(id); return }
        if (id === "picture") { nextPicture(); return }
        // these end the session: the session menu takes over and asks
        if (id === "reboot" || id === "poweroff" || id === "logout") { Session.ask(id); Shell.open("session_menu"); return }
        close()
        if (id === "sleep") Session.suspend()
        else if (id === "lock") Session.lock()
    }
    // Pin an application to the taskbar (Ctrl+P, a right click, or the label on its row)
    function pinnable(c) { return !!c && c.kind === "app" }
    function isPinned(c) { return pinnable(c) && Apps.has(c.id) }
    function togglePin(c) { if (pinnable(c)) { if (Apps.has(c.id)) Apps.unpin(c.id); else Apps.pin(c.id) } }
    // these are menus: Enter and Right open them
    function opensPage(id) { return id === "power" || id === "timer" || id === "fortnite" }
    function onMenu() {
        if (onChips || compact) return false
        if (mode === "power") return opensPage(powerTiles[current].id)
        const c = mode === "search" ? cards[current] : null
        return !!c && c.kind === "action" && opensPage(c.id)
    }
    function activate() {
        if (onChips) { onChips = false; return }
        if (mode === "power") { act(powerTiles[current].id); return }
        if (mode === "fortnite") {
            if (current === 0) { close(); Session.fortnite() } else back()
            return
        }
        if (mode === "timer") {
            const tile = timerTiles[field.text !== "" ? presets.length : current]
            if (tile.s > 0) { Session.poweroffIn(tile.s); close() }
            else if (tile.s < 0) { Session.cancelTimer(); current = 0 }
            return
        }
        const c = compact ? null : cards[current]     // never act on what is not on the screen
        if (!c) { if (!compact && filter !== "all") setFilter("all"); return }     // "Show everything"
        if (c.kind === "answer") { if (c.a.copy) { Quickshell.clipboardText = c.a.copy; close() } }
        else if (c.kind === "action") act(c.id)
        else { Search.open(c); close() }
    }

    // ---- arrows
    function move(dx, dy) {
        if (onChips) {
            if (dy > 0) onChips = false
            else if (dx) { const i = filters.findIndex(f => f.id === filter) + dx; if (filters[i]) setFilter(filters[i].id) }
            return
        }
        if (compact) {
            if (dy > 0) { expanded = true; current = 0 }
            else if (dy < 0) onChips = true
            return
        }
        const i = current
        // Left at the left edge of a page goes back, as Right went in
        if (dx < 0 && (mode === "fortnite" || (mode !== "search" && i % 2 === 0 && (mode === "power" || i < presets.length)))) { back(); return }
        if (mode === "fortnite") {
            if (dy) current = Math.max(0, Math.min(1, i + dy))
        } else if (mode === "search" && tiles) {
            const j = i + dx + tileCols * dy
            if (dy < 0 && i < tileCols) onChips = true
            else if (j >= 0 && j < tiles) current = j
            else if (dy > 0 && Math.floor(i / tileCols) < Math.floor((tiles - 1) / tileCols)) current = tiles - 1
        } else if (mode === "search") {
            // one wide card, then two columns: 0 / 1 2 / 3 4 / …
            const n = cards.length
            if (dy < 0) { if (i === 0) onChips = true; else current = i <= 2 ? 0 : i - 2 }
            else if (dy > 0) { if (i === 0) current = Math.min(1, n - 1); else if (i + 2 < n) current = i + 2; else if (i % 2 === 0 && i + 1 < n) current = i + 1 }
            else if (dx > 0 && i + 1 < n && (i === 0 || i % 2 === 1)) current = i + 1
            // left only from the right column (and from the first row onto the wide card): never up a row
            else if (dx < 0 && (i === 1 || (i > 0 && i % 2 === 0))) current = i === 1 ? 0 : i - 1
        } else if (mode === "power") {
            const j = i + dx + 2 * dy
            if (j >= 0 && j < powerTiles.length) current = j
            else if (dy > 0 && i < powerTiles.length - 1) current = powerTiles.length - 1
        } else {
            // two presets to a row, then the wide ones
            const p = presets.length, n = timerTiles.length
            let j = i
            if (dy > 0) j = i < p ? (i + 2 < p ? i + 2 : p) : i + 1
            else if (dy < 0) j = i < p ? (i >= 2 ? i - 2 : i) : (i === p ? p - 2 : i - 1)
            else j = i + dx
            current = Math.max(0, Math.min(n - 1, j))
        }
    }

    onCardsChanged: if (mode === "search" && current >= cards.length) current = 0
    Connections {
        target: Shell
        function onLauncherChanged() {
            if (!Shell.isOpen("launcher")) return
            win.pointer = Qt.point(-1, -1)
            win.now = new Date(); win.filter = "all"; win.expanded = win.grid; win.show("search"); field.forceActiveFocus()
        }
    }
    // ticks on the minute (or the second) itself, so the header is never late
    SystemClock {
        precision: win.mode === "timer" ? SystemClock.Seconds : SystemClock.Minutes
        enabled: Shell.isOpen("launcher")
        onDateChanged: win.now = date
    }

    // ---- the picture of the header (Settings → App Launcher)
    readonly property string builtinPictures: Quickshell.env("HOME") + "/.local/share/kvarts/builtin/wallpapers"
    readonly property string pictureMode: Config.get("launchers.kvarts.picture_mode", "fixed")
    readonly property string chosenPicture: String(Config.get("launchers.kvarts.picture", "")) || builtinPictures + "/Isolines.jpg"
    property int skipped: 0             // "next picture" while pictures change by themselves
    FolderListModel {
        id: pics
        folder: "file://" + (String(Config.get("launchers.kvarts.folder", "")).trim().replace(/^~(?=\/|$)/, Quickshell.env("HOME")) || win.builtinPictures)
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.avif", "*.JPG", "*.PNG"]
        showDirs: false
        sortField: FolderListModel.Name
    }
    readonly property string picture: {
        if (pictureMode === "none") return ""
        if (pictureMode === "schedule") {
            const h = now.getHours()
            const parts = ["morning", "day", "evening", "night"].map((id, i) => ({
                from: Number(Config.get("launchers.kvarts." + id + "_from", [6, 12, 18, 23][i])),
                path: String(Config.get("launchers.kvarts." + id + "_picture", "")) })).sort((a, b) => a.from - b.from)
            // before the first start it is still the last part of yesterday
            const started = parts.filter(p => p.from <= h)
            return (started.length ? started[started.length - 1] : parts[parts.length - 1]).path || chosenPicture
        }
        if (pictureMode === "cycle" && pics.count > 0) {
            const hours = Math.max(1, Number(Config.get("launchers.kvarts.hours", 3)))
            return pics.get((Math.floor(now.getTime() / (hours * 3600000)) + skipped) % pics.count, "filePath")
        }
        return chosenPicture
    }
    function nextPicture() {
        if (pictureMode === "cycle") { skipped++; return }
        if (pics.count === 0) return
        let i = -1
        for (let k = 0; k < pics.count; k++) if (pics.get(k, "filePath") === picture) { i = k; break }
        Config.set("launchers.kvarts.picture", pics.get((i + 1) % pics.count, "filePath"))
        if (pictureMode !== "fixed") Config.set("launchers.kvarts.picture_mode", "fixed")
    }
    function fileUrl(path) { return path ? "file://" + path.replace(/%/g, "%25").replace(/#/g, "%23").replace(/\?/g, "%3F") : "" }

    MouseArea { anchors.fill: parent; onClicked: win.close() }

    // opening / closing animation: Settings → Animations → App launcher
    Fx { id: fx; target: frame; shown: Shell.isOpen("launcher"); event: "launcher"; edge: Config.get("panels.kvarts.position", "bottom") }

    // ---- sizes. The header is tall alone and short over a list; the list is as tall as what it shows.
    readonly property int tall: art ? 300 : 106
    readonly property int low: art ? 172 : 106
    readonly property int rowH: 56
    readonly property int shadow: 0
    readonly property int listHeight: hintH + rowsHeight
    readonly property int rowsHeight: {
        if (mode === "power") return Math.ceil(powerTiles.length / 2) * rowH + 24
        if (mode === "timer") return (Math.ceil(presets.length / 2) + timerTiles.length - presets.length) * rowH + 24
        if (mode === "fortnite") return 2 * rowH + 60
        if (tiles) return Math.ceil(tiles / tileCols) * tileH + 24
        const under = Math.max(0, Math.min(cards.length - 1, maxResults))
        return cards.length ? 84 + Math.ceil(under / 2) * rowH + 24 : 96
    }
    readonly property int hintH: 22     // the line of keys under the list
    // 0 = header alone, 1 = with the list; moves only while the launcher stands, not when it opens
    property real open: compact ? 0 : 1
    Behavior on open { enabled: fx.p >= 1; NumberAnimation { duration: Anim.dur("launcher"); easing.type: Easing.OutCubic } }
    property real listNow: listHeight
    Behavior on listNow { enabled: fx.p >= 1 && win.open > 0 && !win.compact; NumberAnimation { duration: Anim.dur("launcher"); easing.type: Easing.OutCubic } }
    function between(a, b) { return a + (b - a) * open }

    Item {
        id: frame
        readonly property real cardWidth: Math.min(Config.get("launchers.kvarts.width", 860), parent.width - 40)
        width: cardWidth + win.shadow
        height: card.height + win.shadow
        x: (parent.width - cardWidth) / 2
        // placed for the tallest list, so the search field does not travel while results come and go
        y: Math.max(20, (parent.height - (win.low + Math.max(win.grid ? 4 * win.tileH : 0, 84 + Math.ceil(win.maxResults / 2) * win.rowH) + 24 + win.hintH)) * 0.4)

        Surface {
            material: "menu"
            id: card
            width: frame.cardWidth; height: header.height + body.height + 2
            MouseArea { anchors.fill: parent }   // swallow clicks

            // ---- header
            Item {
                id: header
                x: 1; y: 1; width: parent.width - 2; height: win.between(win.tall, win.low)
                clip: true
                // the art stands a little inside the card, or its corners would stick out of the cut ones
                Image {
                    id: picture
                    visible: win.art
                    anchors { fill: parent; margins: Theme.s2; bottomMargin: 0 } source: win.visible && win.art ? win.fileUrl(win.picture) : ""; fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 1280; asynchronous: true; cache: false; opacity: 0.7
                }
                Rectangle {
                    visible: win.art
                    anchors.fill: picture
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(Theme.paper.r, Theme.paper.g, Theme.paper.b, 0.35) }
                        GradientStop { position: 1.0; color: Theme.paper }
                    }
                }
                Cut { visible: win.art; anchors.fill: picture; hole: true; size: Theme.rTile; corners: Cut.TopLeft | Cut.TopRight; fill: Theme.paper }
                Column {
                    visible: win.art
                    x: 22; y: 16; spacing: 2
                    Text {
                        visible: opacity > 0; opacity: 1 - win.open; height: (1 - win.open) * implicitHeight; clip: true
                        text: win.greeting(); color: Theme.ink
                        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.DemiBold; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
                    }
                    Text {
                        text: Qt.formatTime(win.now, "HH:mm"); color: Theme.inkBright
                        font.family: Theme.fontUi; font.pixelSize: win.between(40, 20); font.weight: Font.Light
                    }
                }
                Column {
                    anchors { right: parent.right; top: parent.top; rightMargin: 22; topMargin: win.art ? 16 : 70 }
                    spacing: 3
                    Text {
                        anchors.right: parent.right; text: win.now.toLocaleDateString(Qt.locale(I18n.lang), "dddd")
                        visible: win.art && opacity > 0; opacity: 1 - win.open; height: (1 - win.open) * implicitHeight; clip: true
                        color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.capitalization: Font.Capitalize
                    }
                    Text {
                        visible: win.art; anchors.right: parent.right; text: win.now.toLocaleDateString(Qt.locale(I18n.lang), "d MMMM")
                        color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    Text {
                        anchors.right: parent.right; visible: Session.poweroffAt > 0
                        text: I18n.tr("Shut down at {time}", { time: win.clock(Session.poweroffAt) })
                        color: Theme.gold; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                        Accessible.role: Accessible.Button
                        Accessible.name: text
                        Accessible.onPressAction: win.show("timer")
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.show("timer") }
                    }
                    Text {
                        anchors.right: parent.right; text: "⟳"; visible: win.art && win.picture !== "" && win.compact
                        color: skip.containsMouse ? Theme.inkBright : Theme.faint; font.pixelSize: Theme.fRow
                        Accessible.role: Accessible.Button
                        Accessible.name: I18n.tr("Next picture")
                        Accessible.onPressAction: win.nextPicture()
                        Press { down: skip.pressed }
                        MouseArea { id: skip; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; onClicked: win.nextPicture() }
                    }
                }

                Item {          // the search field
                    id: line
                    width: win.art ? parent.width * 0.58 : parent.width - 2 * Theme.s3; height: win.art ? 40 : 44; x: (parent.width - width) / 2; y: win.art ? win.between(108, 34) : Theme.s3
                    Cut { anchors.fill: parent; size: Theme.radius * Style.field.radius; fill: Style.field.fill; line: win.onChips ? Theme.line : win.art ? Style.field.focus.line : Style.field.line }
                    Item {      // a magnifier, drawn: no font has to have it
                        x: 13; width: 18; height: 18; anchors.verticalCenter: parent.verticalCenter
                        Rectangle { width: 12; height: 12; radius: 6; color: "transparent"; border.width: 2; border.color: Theme.dim }
                        Rectangle { x: 9; y: 12; width: 8; height: 2; rotation: 45; color: Theme.dim }
                    }
                    TextInput {
                        id: field
                        anchors { left: parent.left; leftMargin: 40; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                        color: Theme.inkBright; selectionColor: Theme.plate; clip: true
                        font.family: Theme.fontUi; font.pixelSize: Theme.fRow
                        focus: true
                        onTextChanged: {
                            win.onChips = false
                            if (win.mode === "power" && text !== "") { const t = text; win.mode = "search"; win.filter = "all"; text = t }
                            if (win.mode === "search") { win.current = 0; win.search() }
                            else if (win.mode === "timer" && text !== "") win.current = win.presets.length
                        }
                        Keys.onEscapePressed: win.back()
                        Keys.onReturnPressed: win.activate()
                        Keys.onEnterPressed: win.activate()
                        Keys.onUpPressed: win.move(0, -1)
                        Keys.onDownPressed: win.move(0, 1)
                        // left and right edit the text while the best hit is selected, and move once you are among the cards
                        function side(e, dx) {
                            const editing = text !== "" && !win.onChips && (win.mode !== "search" || win.current === 0)
                            // at the end of the text Right has no letter to go to: it opens the menu
                            if (dx > 0 && win.onMenu() && (!editing || cursorPosition === text.length)) win.activate()
                            else if (editing) e.accepted = false
                            else win.move(dx, 0)
                        }
                        Keys.onLeftPressed: e => side(e, -1)
                        Keys.onRightPressed: e => side(e, 1)
                        Keys.onPressed: e => {
                            if ((e.modifiers & Qt.ControlModifier) && e.key === Qt.Key_P) {
                                if (win.mode === "search" && !win.compact && !win.onChips) win.togglePin(win.cards[win.current])
                                e.accepted = true
                            }
                            else if (e.key === Qt.Key_Backspace && text === "" && win.mode !== "search") { win.back(); e.accepted = true }
                            else if ((e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) && win.mode === "search") {
                                const n = win.filters.length, i = win.filters.findIndex(f => f.id === win.filter)
                                win.setFilter(win.filters[(i + (e.key === Qt.Key_Tab ? 1 : n - 1)) % n].id); e.accepted = true
                            }
                        }
                        Text {
                            visible: field.text === ""; color: Theme.dim
                            anchors.verticalCenter: parent.verticalCenter; x: 2
                            font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.letterSpacing: Style.label.caps ? 1.6 : 0; font.capitalization: Theme.caps
                            text: win.mode === "timer" ? I18n.tr("Type a time") : win.mode === "power" ? I18n.tr("Power") : win.mode === "fortnite" ? "Fortnite" : I18n.tr("Type to search")
                        }
                    }
                }

                Row {
                    x: win.art ? Math.round((parent.width - width) / 2) : Theme.s3; y: win.art ? win.between(176, 98) : 65; spacing: win.art ? 10 : Theme.s2
                    Repeater {
                        model: win.mode === "search" ? win.filters : [{ id: "back", t: I18n.tr("← BACK") }]
                        delegate: Surface {
                            required property var modelData
                            readonly property bool on: modelData.id === win.filter && !win.compact
                            width: Math.max(62, label.implicitWidth + 24); height: 30; radius: Theme.radius * Style.button.radius
                            // the filter in force is raised; it gets the bright border while the arrows walk among the filters
                            color: on || cma.containsMouse ? Style.button.hover.fill : Style.button.fill
                            border.width: on && win.onChips ? 2 : 1
                            border.color: on && win.onChips ? Theme.accent : on ? Theme.faint : Style.button.line
                            Text { id: label; anchors.centerIn: parent; text: Theme.label(modelData.t); color: parent.on ? Theme.inkBright : Theme.ink
                                   font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.DemiBold; font.letterSpacing: Theme.track }
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.t
                            Accessible.checked: on
                            Accessible.onPressAction: cma.press()
                            MouseArea { id: cma; anchors.fill: parent; hoverEnabled: true
                                        function press() {
                                            if (modelData.id === "back") { win.back(); return }
                                            win.expanded = true; win.setFilter(modelData.id)
                                        }
                                        onClicked: press() }
                        }
                    }
                }

                Canvas {        // a line across, with a dot where the day is now
                    id: wave
                    visible: win.art
                    width: parent.width; height: 26; anchors.bottom: parent.bottom; anchors.bottomMargin: win.between(12, 0)
                    readonly property real day: (win.now.getHours() * 60 + win.now.getMinutes()) / 1440
                    function at(x) { return 13 + 4 * Math.sin(x / width * Math.PI * 3) + 2 * Math.sin(x / width * Math.PI * 7) }
                    onDayChanged: requestPaint()
                    onWidthChanged: requestPaint()
                    onPaint: {
                        const c = getContext("2d")
                        c.reset()
                        c.strokeStyle = Theme.faint; c.lineWidth = 1.2
                        c.beginPath(); c.moveTo(0, at(0))
                        for (let x = 4; x <= width; x += 4) c.lineTo(x, at(x))
                        c.stroke()
                        c.fillStyle = Theme.accent
                        c.beginPath(); c.arc(8 + day * (width - 16), at(8 + day * (width - 16)), 5, 0, 2 * Math.PI); c.fill()
                    }
                }
            }

            // ---- body: grows out of the header
            Item {
                id: body
                anchors.top: header.bottom
                width: parent.width; height: win.listNow * win.open
                clip: true
                Rectangle { width: parent.width; height: 1; color: Theme.line; visible: body.height > 1 && !win.plain }

                // the chosen row or card: one plate that glides to it, whichever list it is in
                Surface {
                    id: plate
                    readonly property Item t: win.sel
                    readonly property bool big: !!t && t === best
                    visible: t !== null && (t.visible !== false)
                    x: t ? win.offset(t, false) : 0; y: t ? win.offset(t, true) : 0; width: t ? t.width : 0; height: t ? t.height : 0
                    scale: t ? t.scale : 1
                    radius: Theme.radius * (big ? Style.tile.radius : Style.row.radius)
                    color: big ? Style.button.on.fill : Style.tile.on.fill
                    border.width: big ? 0 : Style.tile.on.line_width; border.color: Style.tile.on.line
                    readonly property bool glide: win.open >= 0.999
                    Behavior on x { enabled: plate.glide; NumberAnimation { duration: Anim.ms(200); easing.type: Easing.OutCubic } }
                    Behavior on y { enabled: plate.glide; NumberAnimation { duration: Anim.ms(200); easing.type: Easing.OutCubic } }
                    Behavior on width { enabled: plate.glide; NumberAnimation { duration: Anim.ms(200); easing.type: Easing.OutCubic } }
                    Behavior on height { enabled: plate.glide; NumberAnimation { duration: Anim.ms(200); easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: Anim.ms(200) } }
                }

                Text {
                    x: 12; y: win.listHeight - win.hintH - 4; width: parent.width - 24
                    horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                    text: win.mode === "search" ? I18n.tr("↑↓←→ choose · Enter open · Tab filter · Esc back") : I18n.tr("↑↓←→ choose · Enter confirm · Esc back")
                    color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
                }

                // search
                Item {
                    visible: win.mode === "search"
                    x: 12; y: 12; width: parent.width - 24; height: win.rowsHeight - 24

                    Surface {
                        id: best
                        readonly property var c: win.cards.length ? win.cards[0] : null
                        readonly property bool on: win.current === 0 && !win.onChips
                        property color fg: on ? Style.button.on.text : Theme.inkBright
                        Behavior on fg { ColorAnimation { duration: Anim.ms(200) } }
                        visible: c !== null && !win.tiles
                        width: parent.width; height: 84; radius: Theme.radius * Style.tile.radius; border.width: on ? 0 : Style.tile.line_width
                        color: on ? "transparent" : Style.tile.fill
                        border.color: Style.tile.line
                        Behavior on color { ColorAnimation { duration: Anim.ms(200) } }
                        Accessible.role: Accessible.Button
                        Accessible.name: !c ? "" : c.kind === "answer" ? c.a.title : win.nameOf(c)
                        Accessible.focused: on
                        Accessible.onPressAction: { win.current = 0; win.onChips = false; win.activate() }
                        onOnChanged: if (on) win.choose(best)
                        onVisibleChanged: if (on) win.choose(best)
                        Component.onCompleted: if (on) win.choose(best)

                        Loader {
                            x: 18; anchors.verticalCenter: parent.verticalCenter; width: 48; height: 48
                            active: best.c !== null
                            sourceComponent: best.c && best.c.kind === "answer" ? sign : best.c && best.c.kind === "image" ? thumb : icon
                            property var hit: best.c
                            property color fg: best.fg
                        }
                        Column {
                            x: 84; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 200; spacing: 4
                            Text {
                                width: parent.width; elide: Text.ElideRight
                                text: !best.c ? "" : best.c.kind === "answer" ? best.c.a.title : win.nameOf(best.c)
                                color: best.fg; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.DemiBold
                            }
                            Text {
                                width: parent.width; elide: Text.ElideMiddle
                                text: !best.c ? "" : best.c.kind === "answer" ? best.c.a.detail : [Theme.label(win.kindName(best.c.kind)), best.c.detail].filter(t => !!t).join("  /  ")
                                color: best.fg; opacity: 0.65; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                            }
                        }
                        Column {
                            anchors { right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter }
                            spacing: 4
                            visible: !best.c || best.c.kind !== "answer" || best.c.a.copy !== ""
                            Text { anchors.right: parent.right; color: best.fg; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.DemiBold; font.letterSpacing: Theme.track
                                   text: best.c && best.c.kind === "answer" ? Theme.label(I18n.tr("COPY")) : best.c && best.c.kind === "app" ? Theme.label(I18n.tr("LAUNCH")) : Theme.label(I18n.tr("OPEN")) }
                            Text { anchors.right: parent.right; text: Theme.label("↵ ENTER"); color: best.fg; opacity: 0.65; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
                            Text { anchors.right: parent.right; visible: win.pinnable(best.c); color: best.fg; opacity: pinArea.containsMouse ? 1 : 0.65
                                   font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
                                   text: Theme.label(win.isPinned(best.c) ? I18n.tr("CTRL+P UNPIN") : I18n.tr("CTRL+P PIN"))
                                   Press { down: pinArea.pressed }
                                   MouseArea { id: pinArea; anchors.fill: parent; anchors.margins: -4; hoverEnabled: true; onClicked: win.togglePin(best.c) } }
                        }
                        MouseArea { id: bestMa; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; z: -1
                                    onPositionChanged: m => { if (win.pointerMoved(bestMa, m)) { win.current = 0; win.onChips = false } }
                                    onClicked: mouse => { win.current = 0; win.onChips = false
                                        if (mouse.button === Qt.RightButton) win.togglePin(best.c); else win.activate() } }
                    }

                    Grid {
                        visible: win.tiles > 0
                        width: parent.width; columns: win.tileCols
                        Repeater {
                            model: win.tiles
                            delegate: Item {
                                id: tile
                                required property int index
                                readonly property var hit: win.cards[index] || ({ kind: "", name: "", detail: "", id: "", icon: "" })
                                readonly property bool on: win.current === index && !win.onChips
                                width: parent.width / win.tileCols; height: win.tileH
                                Item {      // the plate goes to it
                                    id: spot
                                    anchors { fill: parent; margins: 4 }
                                    readonly property bool on: tile.on
                                    onOnChanged: if (on) win.choose(spot)
                                    onVisibleChanged: if (on) win.choose(spot)
                                    Component.onCompleted: if (on) win.choose(spot)
                                }
                                Accessible.role: Accessible.ListItem
                                Accessible.name: win.nameOf(hit)
                                Accessible.focused: on
                                Accessible.onPressAction: { win.current = index; win.activate() }
                                Press { down: tileMa.pressed; amount: 0.96 }
                                Loader {
                                    anchors.horizontalCenter: parent.horizontalCenter; y: 18; width: 48; height: 48
                                    sourceComponent: icon
                                    property var hit: tile.hit
                                    property color fg: Theme.inkBright
                                }
                                Text {
                                    anchors { left: parent.left; right: parent.right; margins: Theme.s2 + 4 }
                                    y: 76; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText
                                    text: win.nameOf(tile.hit); color: tile.on ? Style.tile.on.text : Theme.ink
                                    font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                                }
                                MouseArea {
                                    id: tileMa
                                    anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onPositionChanged: m => { if (win.pointerMoved(tileMa, m)) { win.current = tile.index; win.onChips = false } }
                                    onClicked: mouse => { win.current = tile.index; win.onChips = false
                                        if (mouse.button === Qt.RightButton) win.togglePin(tile.hit); else win.activate() }
                                }
                            }
                        }
                    }
                    Grid {
                        visible: !win.tiles
                        y: 84; width: parent.width; columns: 2
                        Repeater {
                            model: Math.max(0, Math.min(win.cards.length - 1, win.maxResults))
                            delegate: Entry {
                                required property int index
                                readonly property var hit: win.cards[index + 1] || ({ kind: "", name: "", detail: "", id: "", icon: "" })
                                width: parent.width / 2
                                number: index + 1
                                title: win.nameOf(hit); detail: hit.detail; source: hit
                                on: win.current === index + 1 && !win.onChips
                                pinnable: win.pinnable(hit); pinned: win.isPinned(hit)
                                onPointed: { win.current = index + 1; win.onChips = false }
                                onPicked: { win.current = index + 1; win.onChips = false; win.activate() }
                                onPinToggled: win.togglePin(hit)
                            }
                        }
                    }
                    Column {
                        anchors.centerIn: parent; visible: win.cards.length === 0; spacing: Theme.s2
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: Search.connected ? I18n.tr("Nothing found") : I18n.tr("The search service is not running")
                            color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                        }
                        TextButton {
                            anchors.horizontalCenter: parent.horizontalCenter
                            visible: win.filter !== "all"; asWritten: true; text: I18n.tr("Show everything")
                            onClicked: { win.setFilter("all"); field.forceActiveFocus() }
                        }
                    }
                }

                // power
                Grid {
                    visible: win.mode === "power"
                    x: 12; y: 12; width: parent.width - 24; columns: 2
                    Repeater {
                        model: win.powerTiles
                        delegate: Entry {
                            required property var modelData
                            required property int index
                            width: parent.width / 2
                            number: index + 1
                            title: modelData.t; source: ({ kind: "action", icon: modelData.icon, id: modelData.id })
                            opens: win.opensPage(modelData.id)
                            on: win.current === index
                            onPointed: win.current = index
                            onPicked: { win.current = index; win.activate() }
                        }
                    }
                }

                // Fortnite: the reboot closes everything, so it is asked once more
                Column {
                    visible: win.mode === "fortnite"
                    x: 12; y: 12; width: parent.width - 24
                    Text {
                        width: parent.width; height: 36; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.Wrap
                        text: I18n.tr("The computer reboots into the Easy Anti-Cheat mode at once. Unsaved work is lost.")
                        color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    Repeater {
                        model: [I18n.tr("Reboot into Fortnite"), I18n.tr("Cancel")]
                        delegate: Entry {
                            required property string modelData
                            required property int index
                            width: parent.width
                            number: index + 1
                            title: modelData
                            on: win.current === index
                            onPointed: win.current = index
                            onPicked: { win.current = index; win.activate() }
                        }
                    }
                }

                // shutdown timer
                Flow {
                    visible: win.mode === "timer"
                    x: 12; y: 12; width: parent.width - 24
                    Repeater {
                        model: win.timerTiles.length
                        delegate: Entry {
                            required property int index
                            readonly property var tile: win.timerTiles[index] || ({ t: "", s: 0 })
                            width: tile.wide ? parent.width : parent.width / 2
                            number: index + 1
                            title: tile.t; muted: tile.s === 0
                            on: win.current === index
                            onPointed: win.current = index
                            onPicked: { win.current = index; win.activate() }
                        }
                    }
                }
            }
        }
    }

    // one row of a list: its number, an icon, a name; rows are told apart by hairlines, the current one is framed
    component Entry: Item {
        id: entry
        property int number: 0
        property string title: ""
        property string detail: ""
        property var source: null           // what the icon is drawn from; null = no icon
        property bool on: false
        property bool muted: false
        property bool opens: false          // leads to a page
        property bool pinnable: false       // an application: it can be pinned to the taskbar
        property bool pinned: false
        signal pointed()
        signal picked()
        signal pinToggled()
        height: win.rowH
        Accessible.role: Accessible.ListItem
        Accessible.name: title
        Accessible.description: detail
        Accessible.focused: on
        Accessible.onPressAction: entry.picked()
        onOnChanged: if (on) win.choose(entry)
        onVisibleChanged: if (on) win.choose(entry)
        Component.onCompleted: if (on) win.choose(entry)
        Press { down: entryMa.pressed; amount: 0.985 }
        Rectangle { visible: !win.plain; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; opacity: 0.6 }
        Text { visible: !win.plain; x: 12; anchors.verticalCenter: parent.verticalCenter; text: String(entry.number).padStart(2, "0")
               color: entry.on ? Theme.ink : Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
               Behavior on color { ColorAnimation { duration: Anim.ms(160) } } }
        Loader {
            x: win.plain ? 16 : 42; anchors.verticalCenter: parent.verticalCenter; width: 28; height: 28
            active: entry.source !== null
            sourceComponent: entry.source && entry.source.kind === "image" ? thumb : icon
            property var hit: entry.source
            property color fg: Theme.inkBright
        }
        Column {
            x: (entry.source ? 84 : 42) - (win.plain ? 26 : 0); anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - (entry.pinnable ? 84 : 28); spacing: 1
            Text { width: parent.width; elide: Text.ElideRight; text: entry.title; color: entry.muted ? Theme.faint : Theme.inkBright
                   font.family: Theme.fontUi; font.pixelSize: Theme.fRow }
            Text { width: parent.width; elide: Text.ElideMiddle; text: entry.detail; visible: text !== ""; color: Theme.dim
                   font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
        }
        Text { anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
               visible: entry.opens; text: "›"; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fRow }
        MouseArea { id: entryMa; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onPositionChanged: m => { if (win.pointerMoved(entryMa, m)) entry.pointed() }
                    onClicked: mouse => { if (mouse.button === Qt.RightButton && entry.pinnable) entry.pinToggled(); else entry.picked() } }
        // shown on the current row, and always on a pinned one
        Text { id: pinLabel
               Accessible.role: Accessible.Button
               Accessible.name: text
               Accessible.onPressAction: entry.pinToggled()
               anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
               visible: entry.pinnable && (entry.pinned || entry.on || pinHit.containsMouse)
               text: Theme.label(entry.pinned ? I18n.tr("PINNED") : I18n.tr("PIN"))
               color: entry.pinned ? Theme.inkBright : Theme.dim; opacity: pinHit.containsMouse ? 1 : 0.85
               font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: 1.2
               Press { down: pinHit.pressed }
               MouseArea { id: pinHit; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; onClicked: entry.pinToggled() } }
    }

    // ---- what stands left of a name (`hit` comes from the Loader)
    Component { id: icon; AppIcon {
        readonly property bool action: !!parent.hit && parent.hit.kind === "action"
        readonly property string rawIcon: parent.hit ? parent.hit.icon : ""
        readonly property string symPath: action && rawIcon && !rawIcon.endsWith("-symbolic") ? Icons.path(rawIcon + "-symbolic") : ""
        readonly property bool isSym: action && (symPath !== "" || rawIcon.endsWith("-symbolic"))
        readonly property color fg: parent.fg
        icon: symPath ? symPath : rawIcon
        app: parent.hit && parent.hit.kind === "app" ? parent.hit.id : ""
        size: parent.width
        // Only monochrome `-symbolic` action icons are tinted to text colour; full-colour icons keep their detail
        layer.enabled: isSym
        layer.effect: MultiEffect { brightness: 1; colorization: 1; colorizationColor: fg }
    } }
    Component { id: thumb; Image { source: win.fileUrl(parent.hit ? parent.hit.id : ""); sourceSize: Qt.size(96, 96); fillMode: Image.PreserveAspectCrop; asynchronous: true; cache: false; clip: true } }
    Component { id: sign; Text { text: "="; color: parent.fg; font.family: Theme.fontMono; font.pixelSize: 34; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter } }
}
