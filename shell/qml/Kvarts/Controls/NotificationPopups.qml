import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// The notification popups: a whole notifications package is `NotificationPopups {}`, with the look below. What they do is a
// setting (packages/notifications/kvarts/settings.toml); one written from nothing: packages/notifications/README.md. Lifetime is decided by kvarts-notifyd (it sends `close`);
// this file only decides the look and the in/out animation (Settings → Animations → Notifications).
PanelWindow {
    id: win
    // ---- the look, for the package
    property int pictureSize: 32        // of the program's icon
    property bool drawn: true           // the program's name as a label of a drawing; else a quiet line
    readonly property string pos: Config.get("notifications.kvarts.position", "top-right")
    readonly property string side: pos.endsWith("left") ? "left" : "right"
    readonly property bool pictures: Config.get("notifications.kvarts.pictures", true)
    anchors.top: pos.startsWith("top")
    anchors.bottom: pos.startsWith("bottom")
    anchors.left: pos.endsWith("left")
    anchors.right: pos.endsWith("right")
    margins.top: 12
    margins.bottom: 64
    margins.left: 12
    margins.right: 12
    implicitWidth: Config.get("notifications.kvarts.width", 360)
    implicitHeight: Math.max(1, col.implicitHeight)
    visible: cards.count > 0
    color: "transparent"
    exclusiveZone: 0
    // KWin makes the window type from this name, and by it leaves notifications out of screen shares
    WlrLayershell.namespace: "utility"
    WlrLayershell.layer: WlrLayer.Overlay

    // what is on screen: Notifications.list plus the ones still playing their way out
    ListModel { id: cards }
    function sync() {
        const live = Notifications.list.map(n => n.id)
        for (let i = 0; i < cards.count; i++)
            if (!live.includes(cards.get(i).nid)) cards.setProperty(i, "leaving", true)
        for (const n of Notifications.list) {
            let known = false
            for (let i = 0; i < cards.count; i++) if (cards.get(i).nid === n.id) known = true
            if (known) continue
            cards.insert(0, { nid: n.id, leaving: false })
            // the others of its pile come up with it, so that an open pile stays together
            let to = 1
            for (let i = 1; i < cards.count; i++) {
                const other = Notifications.list.find(x => x.id === cards.get(i).nid)
                if (other && pileOf(other) === pileOf(n)) { if (i !== to) cards.move(i, to, 1); to++ }
            }
        }
        const all = {}
        for (let i = 0; i < cards.count; i++) {
            const c = cards.get(i), n = c.leaving ? null : Notifications.list.find(x => x.id === c.nid)
            if (n) { const k = pileOf(n); (all[k] = all[k] || []).push(c.nid) }
        }
        piles = all
        const open = {}
        for (const k in opened) if (all[k] && all[k].length > 1) open[k] = true
        opened = open
    }
    // several from one program lie in a pile, the newest on top; its counter opens it
    readonly property bool piling: Config.get("notifications.kvarts.pile", true)
    onPilingChanged: sync()
    property var piles: ({})                // pile -> ids, newest first
    property var opened: ({})
    function pileOf(n) { return piling && n.urgency !== 2 ? (n.app || "") + "|" + (n.kind || "") : "#" + n.id }
    function unfold(k, on) { const o = Object.assign({}, opened); if (on) o[k] = true; else delete o[k]; opened = o }
    function drop(nid) { for (let i = 0; i < cards.count; i++) if (cards.get(i).nid === nid) { cards.remove(i); return } }
    Connections { target: Notifications; function onListChanged() { win.sync() } }
    Component.onCompleted: sync()

    Column {
        id: col
        width: parent.width
        spacing: Theme.s2
        move: Transition { NumberAnimation { properties: "y"; duration: Anim.ms(180); easing.type: Easing.OutCubic } }
        Repeater {
            model: cards
            delegate: Item {
                id: slot
                required property int nid
                required property bool leaving
                // keep the last data while the card animates out
                property var n: ({ id: nid, app: "", summary: "", body: "", actions: [], urgency: 1 })
                readonly property var live: Notifications.list.find(x => x.id === nid)
                onLiveChanged: if (live) n = live
                Component.onCompleted: if (live) n = live
                readonly property string pile: win.pileOf(n)
                readonly property var mates: win.piles[pile] || []
                readonly property bool head: mates.length === 0 || mates[0] === nid
                readonly property bool open: win.opened[pile] === true
                readonly property bool folded: !head && !open
                readonly property int under: head && !open ? Math.min(2, mates.length - 1) : 0
                readonly property string shape: win.pictures ? Notifications.shape(n) : (n.image_w > 0 ? "avatar" : "")
                width: col.width
                visible: !folded || fx.active
                // Keep steady height while animating in/out so the PanelWindow never resizes per-frame
                // (which shifts/clips ShaderEffect animations like `ink`); col.move slides remaining cards on drop.
                height: card.height + Math.max(0, under) * 5 - (below ? Theme.s2 - Style.section.split : 0)
                // an open pile is one card of parted rows, if that is how the style draws cards
                readonly property bool joined: Style.section.split > 0 && open && mates.length > 1
                readonly property bool above: joined && mates[0] !== nid
                readonly property bool below: joined && mates[mates.length - 1] !== nid
                property bool ready: false
                Timer { running: true; interval: 1; onTriggered: slot.ready = true }
                onLeavingChanged: if (leaving && !fx.active) win.drop(slot.nid)

                // looked at or carried away: neither it nor its pile leaves by itself
                readonly property bool held: !leaving && (hover.hovered || area.dragging || close.activeFocus)
                property bool expanded: false       // a long text is shown whole
                onHeldChanged: { for (const id of (mates.length ? mates : [nid])) Notifications.hold(id, held) }
                HoverHandler { id: hover }

                Fx {
                    id: fx; target: card; shown: slot.ready && !slot.leaving && !slot.folded; event: "notify"
                    edge: win.side
                    onActiveChanged: if (!active && slot.leaving) win.drop(slot.nid)
                }
                // the edges of the ones below
                Repeater {
                    model: Math.max(0, slot.under)
                    Surface {
                        material: "notice"
                        required property int index
                        z: -1 - index
                        x: Theme.s2 * (index + 1); width: slot.width - 2 * x
                        height: 24; y: card.height - height + 5 * (index + 1)
                        opacity: card.opacity
                    }
                }
                Surface {
                    material: "notice"
                    id: card
                    x: area.pull
                    corners: (slot.above ? 0 : Cut.TopLeft | Cut.TopRight) | (slot.below ? 0 : Cut.BottomLeft | Cut.BottomRight)
                    others: slot.joined ? Theme.rTag : 0
                    width: parent.width
                    height: body.implicitHeight + (slot.shape === "banner" ? 4 : 0) + 24
                    // a critical one is marked by a red hairline and says so in a word
                    readonly property bool urgent: slot.n.urgency === 2
                    border.color: urgent ? Theme.red : matter.line
                    Accessible.role: urgent ? Accessible.AlertMessage : Accessible.Notification
                    Accessible.name: [urgent ? I18n.tr("Urgent") : "", slot.n.app, slot.n.summary].filter(x => x).join(": ")
                    Accessible.description: String(slot.n.body || "").replace(/<[^>]*>/g, "")
                    Accessible.onPressAction: Notifications.open(slot.n, true)

                    NoteTime { anchors.fill: parent; noteId: slot.nid }

                    // a click opens the file or the program, the middle button only closes; pulled to the edge of the
                    // screen it is put away, pulled anywhere else it gives its files
                    FileArea {
                        id: area
                        anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        paths: slot.n.files || []; picture: slot.n.image_w > 0 ? slot.n.image : ""
                        swipe: win.side === "left" ? "left" : "right"
                        onClicked: m => {
                            if (moved) return
                            if (m.button === Qt.LeftButton) Notifications.open(slot.n, true); else Notifications.dismiss(slot.nid)
                        }
                        onSwiped: Notifications.dismiss(slot.nid)
                        onTaken: Notifications.dismiss(slot.nid)
                    }

                    Column {
                        id: body
                        x: Theme.s3; y: slot.shape === "banner" ? 4 : 12
                        width: parent.width - 2 * Theme.s3
                        spacing: 12
                        CoverArt {
                            visible: slot.shape === "banner"
                            x: -12; width: card.width - 8
                            height: visible ? Math.min(card.width * 0.56, width * slot.n.image_h / slot.n.image_w) : 0
                            radius: Math.max(0, Theme.radius - 3)
                            note: "image-x-generic-symbolic"
                            source: visible ? FilePick.url(slot.n.image) : ""
                            Cut {
                                visible: slot.n.kind === "recording"
                                anchors.centerIn: parent; width: 44; height: 44; size: Theme.rTile; fill: Qt.alpha(Theme.paper, 0.85); line: Theme.line
                                Icon { anchors.centerIn: parent; name: "media-playback-start-symbolic"; size: 20; color: Theme.inkBright }
                            }
                        }
                        Row {
                            id: inner
                            width: parent.width
                            spacing: 12
                            NotePicture { id: pic; visible: slot.shape !== "banner" && slot.shape !== "side"; note: slot.n; size: slot.shape === "avatar" ? Math.max(40, win.pictureSize) : win.pictureSize }
                            CoverArt {
                                id: tall
                                visible: slot.shape === "side"
                                width: 84; height: visible ? Math.min(150, 84 * slot.n.image_h / slot.n.image_w) : 0
                                radius: Math.max(0, Theme.radius - 2); note: "image-x-generic-symbolic"
                                source: visible ? FilePick.url(slot.n.image) : ""
                            }
                            Column {
                                width: parent.width - (pic.visible ? pic.width + 12 : tall.visible ? tall.width + 12 : 0)
                                spacing: Theme.s1
                                Tag { visible: card.urgent; text: I18n.tr("Urgent"); danger: true }
                                SectionLabel { text: String(slot.n.app || ""); visible: win.drawn && text !== ""; implicitHeight: 16 }
                                Text { text: String(slot.n.app || ""); visible: !win.drawn && text !== ""; textFormat: Text.PlainText; width: parent.width; elide: Text.ElideRight
                                       color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                                Text { text: slot.n.summary || ""; color: Theme.inkBright; width: parent.width
                                       font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold; wrapMode: Text.Wrap; textFormat: Text.PlainText }
                                Text { id: words; visible: text !== ""; text: slot.n.body || ""; color: Theme.ink; width: parent.width
                                       font.family: Theme.fontUi; font.pixelSize: Theme.fBody; wrapMode: Text.Wrap
                                       textFormat: Text.StyledText; maximumLineCount: slot.expanded ? 30 : 5; elide: Text.ElideRight }
                                TextButton {
                                    visible: words.visible && (slot.expanded || words.truncated)
                                    asWritten: true
                                    text: slot.expanded ? I18n.tr("Show less") : I18n.tr("Show all")
                                    onClicked: slot.expanded = !slot.expanded
                                }
                                // long names of actions go on in a second row
                                Flow {
                                    width: parent.width; topPadding: Theme.s1
                                    spacing: Theme.s2; visible: (slot.n.actions || []).length > 0
                                    Repeater {
                                        model: slot.n.actions || []
                                        delegate: TextButton {
                                            required property var modelData
                                            width: Math.min(implicitWidth, parent.width)
                                            text: modelData.label
                                            onClicked: Notifications.invoke(slot.nid, modelData.key)
                                        }
                                    }
                                }
                                TextButton {
                                    visible: slot.head && slot.mates.length > 1
                                    asWritten: true
                                    text: slot.open ? I18n.tr("Fold") : I18n.tr("%1 more").arg(slot.mates.length - 1)
                                    onClicked: win.unfold(slot.pile, !slot.open)
                                }
                            }
                        }
                    }
                    Row {
                        anchors { right: parent.right; top: parent.top; margins: 8 }
                        spacing: Theme.s1
                        readonly property bool shown: (hover.hovered || close.activeFocus) && !area.dragging && !slot.leaving
                        NoteActs { note: slot.n; anchors.verticalCenter: parent.verticalCenter; opacity: parent.shown ? 1 : 0 }
                        GlyphButton {
                            id: close
                            anchors.verticalCenter: parent.verticalCenter
                            icon: "window-close-symbolic"; tip: I18n.tr("Close")
                            opacity: parent.shown ? 1 : 0
                            onClicked: Notifications.dismiss(slot.nid)
                        }
                    }
                }
            }
        }
    }
}
