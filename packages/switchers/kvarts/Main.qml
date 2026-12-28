/*
 Kvarts window switcher (Alt+Tab): one row of live thumbnails on a sheet, the chosen one larger in a frame that glides.
 Under the line each has its icon, the chosen one also its name; nothing else is written under the row.
 KWin draws it: Theme, Anim, I18n and the controls come from `kit` (scripts/kvarts-kwin-kit), there is no Quickshell here.
 */

import QtQuick
import QtQuick.Window
import org.kde.kwin as KWin
import org.kde.kirigami as Kirigami
import "kit"

KWin.TabBoxSwitcher {
    id: tabBox

    // the theme as it is now, before anything of the picture is built
    onVisibleChanged: if (visible) Config.refresh()

    component Glide: NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic }

    Instantiator {
        active: tabBox.visible
        delegate: Window {
            id: win
            visible: true
            color: "transparent"
            flags: Qt.BypassWindowManagerHint | Qt.FramelessWindowHint | Qt.ToolTip

            readonly property rect screen: tabBox.screenGeometry
            readonly property int rise: Theme.s2        // the way of the entrance
            // never smaller than it has been: the sheet folds inside it when a window is closed, the window stands still
            property int wide: 0
            property int high: 0
            width: Math.max(wide, sheet.wide)
            height: Math.max(high, sheet.high) + 2 * rise
            x: Math.round(screen.x + (screen.width - width) / 2)
            y: Math.round(screen.y + (screen.height - height) / 2)
            onSceneGraphError: () => {}                 // else a graphics reset ends KWin

            FocusScope {
                id: sheet
                focus: true
                readonly property int wide: Math.round(Math.max(row.wide, Math.min(row.room, 240)) + 2 * Theme.s4)
                readonly property int high: Math.round(Theme.s4 + row.tall + Theme.s2 + rule.height + Theme.s2 + names.height + Theme.s3)
                onWideChanged: win.wide = Math.max(win.wide, wide)
                onHighChanged: win.high = Math.max(win.high, high)
                width: wide; height: high
                Behavior on width { enabled: sheet.ready; Glide {} }
                Behavior on height { enabled: sheet.ready; Glide {} }
                x: Math.round((win.width - width) / 2)

                // comes up once, with everything already in its place
                property bool ready: false
                property real shown: 0
                y: Math.round((win.height - height) / 2 + win.rise * (1 - shown))
                opacity: shown
                Behavior on shown { NumberAnimation { duration: Anim.appear; easing.type: Easing.OutCubic } }
                Component.onCompleted: { row.place(); Qt.callLater(() => { sheet.shown = 1; sheet.ready = true }) }

                function step(by) {
                    const n = tiles.count
                    if (n > 0) tabBox.currentIndex = (tabBox.currentIndex + by + n) % n
                }
                function close(i) {
                    if (i >= 0 && typeof tabBox.model.close !== "undefined") tabBox.model.close(i)
                }
                Keys.onPressed: event => {
                    switch (event.key) {
                    case Qt.Key_Left: case Qt.Key_Up: step(-1); break
                    case Qt.Key_Right: case Qt.Key_Down: step(1); break
                    case Qt.Key_Home: if (tiles.count) tabBox.currentIndex = 0; break
                    case Qt.Key_End: if (tiles.count) tabBox.currentIndex = tiles.count - 1; break
                    case Qt.Key_Delete: case Qt.Key_Q: close(tabBox.currentIndex); break
                    default: return
                    }
                    event.accepted = true
                }

                Surface { anchors.fill: parent; material: "window" }

                // ---- the row ----
                Item {
                    id: row
                    x: Math.round((sheet.width - width) / 2); y: Theme.s4
                    width: wide; height: tall
                    Behavior on width { enabled: sheet.ready; Glide {} }
                    Behavior on height { enabled: sheet.ready; Glide {} }
                    readonly property real room: Math.floor(win.screen.width * 0.92) - 2 * Theme.s4
                    readonly property real full: win.screen.height * Math.max(10, Config.get("wm.switcher_size", 22)) / 100
                    readonly property real rest: 0.82          // how large the others are beside the chosen one
                    readonly property int gap: Theme.s3
                    readonly property int current: tabBox.currentIndex
                    // where everything stands: [{x, y, w, h}], and what follows from it
                    property var spots: []
                    property var picked: null   // the chosen one's spot: written by place(), so the frame reads one thing
                    property real tall: full
                    property real shift: 0
                    property real wide: 240
                    clip: scrolls
                    property bool scrolls: false

                    // The sheet keeps its size while the choice moves: it has room for the widest window as the chosen
                    // one. Many windows make the row lower, down to about a half, then it scrolls just enough.
                    function place() {
                        const n = tiles.count, r = []
                        for (let i = 0; i < n; i++) { const t = tiles.itemAt(i); r.push(t ? t.ratio : 1.6) }
                        if (!n) { spots = []; picked = null; tall = Math.round(full * 0.5); wide = Math.min(room, 240); scrolls = false; return }
                        const sum = r.reduce((a, b) => a + b, 0), most = Math.max(...r)
                        const need = (sum * rest + most * (1 - rest)) * full, gaps = gap * (n - 1)
                        const f = Math.max(0.55, Math.min(1, (room - gaps) / need))
                        const h = Math.round(full * f), fit = Math.min(room, Math.ceil(need * f + gaps))
                        const out = []
                        let x = 0
                        for (let i = 0; i < n; i++) {
                            const th = i === current ? h : Math.round(h * rest), tw = Math.round(th * r[i])
                            out.push({ x: x, y: Math.round((h - th) / 2), w: tw, h: th })
                            x += tw + gap
                        }
                        const all = x - gap
                        let s = (fit - all) / 2
                        if (all > fit) {
                            const c = out[Math.max(0, Math.min(n - 1, current))], peek = gap * 3
                            s = Math.min(shift, 0)
                            if (c.x + s < peek) s = peek - c.x
                            if (c.x + c.w + s > fit - peek) s = fit - peek - c.x - c.w
                            s = Math.max(fit - all, Math.min(0, s))
                        }
                        scrolls = need * f + gaps > room + 1
                        tall = h; wide = fit; shift = Math.round(s); spots = out; picked = out[current] || null
                    }
                    onCurrentChanged: place()
                    onFullChanged: place()
                    onRoomChanged: place()

                    // the pointer chooses only once it has really moved: the row also moves under a pointer at rest
                    property point pointer: Qt.point(-1, -1)
                    function pointed(item, mouse, index) {
                        const p = item.mapToItem(sheet, mouse.x, mouse.y), was = pointer
                        if (was.x >= 0 && Math.abs(p.x - was.x) + Math.abs(p.y - was.y) < 3) return
                        pointer = p
                        if (was.x >= 0) tabBox.currentIndex = index
                    }

                    // another window of the same program is in the row: the name alone would not tell them apart
                    function twin(index) {
                        const me = tiles.itemAt(index)
                        for (let i = 0; me && i < tiles.count; i++) {
                            const other = tiles.itemAt(i)
                            if (i !== index && other && other.program === me.program) return true
                        }
                        return false
                    }

                    Repeater {
                        id: tiles
                        model: tabBox.model
                        onCountChanged: Qt.callLater(row.place)

                        Item {
                            id: tile
                            required property int index
                            required property var model
                            readonly property bool chosen: index === row.current
                            readonly property var spot: row.spots[index] || { x: 0, y: 0, w: 0, h: 0 }
                            readonly property var client: thumb.client
                            // hidden from recordings: its picture or name here would get into one
                            readonly property bool secret: !!client && client.excludeFromCapture === true
                            readonly property real ratio: client && client.width > 0 && client.height > 0
                                ? Math.max(0.5, Math.min(2.4, client.width / client.height)) : 1.6
                            readonly property string program: {
                                const c = client ? String(client.resourceClass || "").split(".").pop() : ""
                                return c.split(/[-_ ]+/).filter(w => w).map(w => w.charAt(0).toUpperCase() + w.slice(1)).join(" ")
                            }
                            // what tells it from its twin: the title without the program's name at its end
                            readonly property string brief: {
                                if (secret) return ""
                                const name = program.toLowerCase()
                                let t = String(model.caption || "").replace(/\s+/g, " ").trim()
                                const end = t.match(/^(.*\S) [—–-] ([^—–]+)$/)
                                if (name && end && end[2].toLowerCase().includes(name)) t = end[1]
                                return t.toLowerCase() === name ? "" : t
                            }
                            readonly property bool closeable: model.closeable === true && typeof tabBox.model.close !== "undefined"
                            onRatioChanged: Qt.callLater(row.place)

                            // moves in fractions, stands on whole pixels: else the edge of the picture shows beside its cut
                            property real x1: spot.x + row.shift
                            property real x2: spot.x + row.shift + spot.w
                            property real y1: spot.y
                            property real y2: spot.y + spot.h
                            Behavior on x1 { enabled: sheet.ready; Glide {} }
                            Behavior on x2 { enabled: sheet.ready; Glide {} }
                            Behavior on y1 { enabled: sheet.ready; Glide {} }
                            Behavior on y2 { enabled: sheet.ready; Glide {} }
                            x: Math.round(x1); y: Math.round(y1); width: Math.round(x2) - x; height: Math.round(y2) - y
                            clip: true          // KWin draws the window's shadow around its picture

                            Accessible.name: secret ? program : model.caption
                            Accessible.role: Accessible.ListItem

                            Rectangle { anchors.fill: parent; color: Theme.well }
                            KWin.WindowThumbnail {
                                id: thumb
                                anchors.fill: parent
                                wId: tile.model.windowId
                                visible: !tile.secret
                                opacity: tile.model.minimized ? 0.45 : 1
                            }
                            Column {
                                anchors.centerIn: parent
                                width: parent.width - 2 * Theme.s2
                                visible: tile.secret
                                spacing: Theme.s2
                                Kirigami.Icon { anchors.horizontalCenter: parent.horizontalCenter; width: 48; height: 48; source: tile.model.icon }
                                Text {
                                    width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                                    text: I18n.tr("Hidden from recording"); color: Theme.dim
                                    font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                                }
                            }
                            // what is not chosen steps back
                            Rectangle {
                                anchors.fill: parent; color: Theme.paper; opacity: tile.chosen ? 0 : 0.35
                                Behavior on opacity { enabled: sheet.ready; Glide {} }
                            }
                            Cut { anchors.fill: parent; hole: true; fill: Theme.paper; line: Theme.line; size: Theme.rTile }
                            Tag {
                                x: Theme.s2; y: parent.height - height - Theme.s2
                                width: Math.min(implicitWidth, parent.width - 2 * Theme.s2)
                                visible: tile.model.minimized === true
                                color: Theme.paper; text: I18n.tr("Minimised")
                            }

                            MouseArea {
                                id: area
                                anchors.fill: parent
                                hoverEnabled: true
                                acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                                onPositionChanged: mouse => row.pointed(area, mouse, tile.index)
                                onClicked: mouse => {
                                    if (mouse.button === Qt.LeftButton) tabBox.model.activate(tile.index)
                                    else if (tile.closeable) sheet.close(tile.index)
                                }
                            }
                            Cut {
                                anchors { right: parent.right; top: parent.top; margins: Theme.s2 }
                                width: 24; height: 24; size: Theme.rTag
                                visible: tile.closeable && (area.containsMouse || cross.containsMouse)
                                fill: cross.containsMouse ? Theme.red : Theme.paper
                                line: cross.containsMouse ? Theme.red : Theme.plate
                                Repeater {
                                    model: 2
                                    Rectangle {
                                        required property int index
                                        anchors.centerIn: parent; width: 12; height: 1.4; antialiasing: true
                                        rotation: index ? 45 : -45; color: Theme.inkBright
                                    }
                                }
                                MouseArea {
                                    id: cross
                                    anchors.fill: parent; hoverEnabled: true
                                    onPositionChanged: mouse => row.pointed(cross, mouse, tile.index)
                                    onClicked: sheet.close(tile.index)
                                }
                            }
                        }
                    }

                    // the frame of the choice: one thing that moves, over all of them
                    Cut {
                        id: frame
                        readonly property var spot: row.picked
                        visible: spot !== null
                        x: spot ? spot.x + row.shift : 0; y: spot ? spot.y : 0
                        width: spot ? spot.w : 0; height: spot ? spot.h : 0
                        fill: "transparent"; line: Style.tile.on.line; lineWidth: Style.tile.on.line_width; size: Theme.radius * Style.tile.radius
                        Behavior on x { enabled: sheet.ready; Glide {} }
                        Behavior on y { enabled: sheet.ready; Glide {} }
                        Behavior on width { enabled: sheet.ready; Glide {} }
                        Behavior on height { enabled: sheet.ready; Glide {} }
                    }
                }

                // ---- the line the choice slides along ----
                Item {
                    id: rule
                    x: Theme.s4; y: row.y + row.height + Theme.s2; width: sheet.width - 2 * Theme.s4; height: 2
                    visible: tiles.count > 0
                    clip: true
                    Rectangle { width: parent.width; height: 1; color: Theme.line }
                    Rectangle { x: frame.x + row.x - rule.x; width: frame.width; height: 2; color: Theme.accent; visible: frame.visible }
                }

                // ---- under it each window's icon, and the name of the chosen one ----
                Item {
                    id: names
                    x: row.x; y: rule.y + rule.height + Theme.s2; width: row.width
                    height: Math.max(24, Math.ceil(Theme.fBody * 1.6))
                    clip: row.scrolls
                    Repeater {
                        model: tiles.count
                        Item {
                            id: label
                            required property int index
                            readonly property Item tile: { tiles.count; row.spots; return tiles.itemAt(index) }
                            readonly property bool twin: { tiles.count; row.spots; return row.twin(index) }
                            // 0 → 1: the name grows out of the icon
                            property real open: index === row.current ? 1 : 0
                            Behavior on open { enabled: sheet.ready; Glide {} }
                            // as wide as it can be without covering the icons beside it
                            readonly property real most: {
                                const s = row.spots, c = s[index]
                                let half = row.wide / 2
                                for (const n of [s[index - 1], s[index + 1]])
                                    if (c && n) half = Math.min(half, Math.abs(n.x + n.w / 2 - c.x - c.w / 2) - 12 - Theme.s2)
                                return 2 * half
                            }
                            readonly property real room: Math.max(0, Math.min(Math.ceil(name.implicitWidth), 360, most - 24 - Theme.s2))
                            readonly property real middle: tile ? tile.x + (tile.width - width) / 2 : 0
                            width: Math.round(24 + open * (Theme.s2 + room)); height: names.height
                            // under the middle of its window; the chosen one also stays inside the row
                            x: Math.round(middle + open * (Math.max(0, Math.min(names.width - width, middle)) - middle))
                            clip: true

                            Kirigami.Icon {
                                width: 24; height: 24; anchors.verticalCenter: parent.verticalCenter
                                source: label.tile ? label.tile.model.icon : ""
                                opacity: 0.5 + 0.5 * label.open
                            }
                            Text {
                                id: name
                                x: 24 + Theme.s2; width: label.room; anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight; textFormat: Text.PlainText; maximumLineCount: 1
                                text: !label.tile ? "" : label.twin && label.tile.brief ? label.tile.program + "  ·  " + label.tile.brief : label.tile.program
                                opacity: label.open
                                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.Medium
                            }
                        }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    visible: tiles.count === 0
                    text: I18n.tr("No open windows"); color: Theme.dim
                    font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
            }
        }
    }
}
