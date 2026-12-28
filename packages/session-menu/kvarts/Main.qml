import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The session menu of the `session-menu` slot: arrows or 1-5 choose, Enter does it, Esc or a click beside closes.
// Log out, restart and shut down are always asked about first (also for the launcher: Session.asked); the windows are
// then closed the normal way, so that programs can ask to save, and what stays open is named before going on anyway.
PanelWindow {
    id: win
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-session-menu"
    WlrLayershell.keyboardFocus: Shell.isOpen("session_menu") ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Theme.scrim(Config.get("session-menu.kvarts.dim", 55) / 100 * fx.p)
    visible: Shell.isOpen("session_menu") || fx.active

    property int current: 0
    readonly property int tileW: 136
    readonly property int tileH: 128
    property point pointer: Qt.point(-1, -1)   // where the pointer was last seen; -1 = not yet
    readonly property var tiles: [
        { id: "lock", t: I18n.trc("session menu", "Lock"), icon: "system-lock-screen" },
        { id: "sleep", t: I18n.trc("session menu", "Sleep"), icon: "system-suspend" },
        { id: "logout", t: I18n.trc("session menu", "Log out"), icon: "system-log-out" },
        { id: "reboot", t: I18n.trc("session menu", "Restart"), icon: "system-reboot" },
        { id: "poweroff", t: I18n.trc("session menu", "Shut down"), icon: "system-shutdown" },
    ]

    function close() { Shell.close("session_menu") }
    function act(id) {
        if (id === "lock") { close(); Session.lock() }
        else if (id === "sleep") { close(); Session.suspend() }
        else ask(id)
    }

    // ---- "really?" ----
    property string question: ""        // "logout", "reboot", "poweroff"; "" = none
    property bool closing: false        // confirmed: the windows are being closed
    property bool stuck: false          // some did not close
    readonly property var words: ({
        logout: { title: I18n.tr("Log out now?"), go: I18n.trc("session question", "Log out"), anyway: I18n.tr("Log out anyway") },
        reboot: { title: I18n.tr("Restart now?"), go: I18n.trc("session question", "Restart"), anyway: I18n.tr("Restart anyway") },
        poweroff: { title: I18n.tr("Shut down now?"), go: I18n.trc("session question", "Shut down"), anyway: I18n.tr("Shut down anyway") },
    })
    readonly property var open: Windows.taskbar
    function names() {
        const all = open.map(w => Windows.programName(w.app) || w.title)
        return all.filter((n, i) => all.indexOf(n) === i).join(", ")
    }
    function ask(id) {
        if (!words[id]) return
        closing = false; stuck = false; patience.stop()
        question = id
        Shell.open("session_menu")
        Qt.callLater(focusFirst)
    }
    // the question starts on Cancel
    function focusFirst() { if (question === "") keys.forceActiveFocus(); else cancel.forceActiveFocus() }
    function confirm() {
        closing = true
        cancel.forceActiveFocus()       // the button just pressed goes away
        for (const w of open) Windows.close(w.id)
        patience.restart()
        finishIfClear()
    }
    function finishIfClear() { if (closing && open.length === 0) finish() }
    function finish() {
        const what = question
        closing = false; patience.stop()
        close()
        if (what === "logout") Session.logout()
        else if (what === "reboot") Session.reboot()
        else if (what === "poweroff") Session.poweroff()
    }
    onOpenChanged: finishIfClear()
    Timer { id: patience; interval: 4000; onTriggered: win.stuck = true }
    Connections { target: Session; function onAsked(what) { win.ask(what) } }
    function step(d) { current = (current + d + tiles.length) % tiles.length }

    // Enter right after opening must do the harmless thing: always start at Lock
    property bool wasOpen: false
    Connections {
        target: Shell
        function onPopupChanged() {
            const now = Shell.isOpen("session_menu")
            if (now) { win.current = 0; win.pointer = Qt.point(-1, -1); Qt.callLater(win.focusFirst) }
            // closed: the question goes with it (the launcher closing on its way here is not that)
            else if (win.wasOpen) { win.question = ""; win.closing = false; patience.stop() }
            win.wasOpen = now
        }
    }
    onVisibleChanged: if (visible) focusFirst()

    Item {
        id: keys
        focus: true
        Keys.onLeftPressed: win.step(-1)
        Keys.onRightPressed: win.step(1)
        Keys.onTabPressed: win.step(1)
        Keys.onBacktabPressed: win.step(-1)
        Keys.onReturnPressed: event => { if (!event.isAutoRepeat) win.act(win.tiles[win.current].id) }
        Keys.onEnterPressed: event => { if (!event.isAutoRepeat) win.act(win.tiles[win.current].id) }
        Keys.onEscapePressed: win.close()
        Keys.onPressed: event => {
            const i = event.key - Qt.Key_1
            if (event.isAutoRepeat || i < 0 || i >= win.tiles.length) return
            event.accepted = true
            win.current = i
            win.act(win.tiles[i].id)
        }
    }
    MouseArea { anchors.fill: parent; onClicked: win.close() }
    Fx { id: fx; target: stage; shown: Shell.isOpen("session_menu"); event: "session"; edge: "none" }

    Item {
    id: stage
    anchors.centerIn: parent
    width: row.width; height: row.height
    visible: win.question === ""
    // which one is the main action is not known here, so the chosen one is not white: one raised plate with a bright
    // border glides between the buttons
    Row {
        spacing: row.spacing
        Repeater { model: win.tiles; Surface { material: "menu"; required property int index; width: win.tileW; height: win.tileH; scale: tilesRep.count > index ? tilesRep.itemAt(index).scale : 1 } }
    }
    // `count` makes it look again once the tiles exist: itemAt() itself does not notify, and without the plate the
    // chosen tile looks like the others until the choice moves
    SlidePlate {
        host: stage; item: tilesRep.count > win.current ? tilesRep.itemAt(win.current) : null; snap: !Shell.isOpen("session_menu")
        radius: Theme.radius; color: Style.tile.on.fill; border.color: Style.tile.on.line; border.width: Style.tile.on.line_width
    }
    Row {
        id: row
        spacing: Theme.s2 + Theme.s1
        Repeater {
            id: tilesRep
            model: win.tiles
            Item {
                id: tile
                required property var modelData
                required property int index
                readonly property bool on: win.current === index
                width: win.tileW; height: win.tileH
                Accessible.role: Accessible.Button
                Accessible.name: modelData.t
                Accessible.focused: on
                Accessible.onPressAction: win.act(modelData.id)
                Press { down: ma.pressed }
                Text { x: 14; y: 10; text: "0" + (tile.index + 1); color: tile.on ? Theme.dim : Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
                Icon { anchors.horizontalCenter: parent.horizontalCenter; y: 34; size: 36; weight: 1.1; color: tile.on ? Theme.inkBright : Theme.ink
                       name: tile.modelData.icon + "-symbolic"; fallback: tile.modelData.icon }
                Text {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: Theme.s2; rightMargin: Theme.s2; bottomMargin: Theme.s3 }
                    horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                    // a longer translation or a wider font shrinks the label instead of cutting it
                    fontSizeMode: Text.HorizontalFit; minimumPixelSize: 8
                    text: tile.modelData.t; color: tile.on ? Theme.inkBright : Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.Medium
                }
                MouseArea {
                    id: ma
                    anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    // the menu appears under a resting pointer: only a pointer that moves chooses
                    onPositionChanged: mouse => {
                        const p = mapToItem(null, mouse.x, mouse.y)
                        if (win.pointer.x >= 0 && (p.x !== win.pointer.x || p.y !== win.pointer.y)) win.current = tile.index
                        win.pointer = p
                    }
                    onClicked: win.act(tile.modelData.id)
                }
            }
        }
    }
    Text {
        anchors { top: row.bottom; topMargin: Theme.s4; horizontalCenter: row.horizontalCenter }
        text: I18n.tr("← → or 1–5 choose · Enter confirm · Esc close")
        color: Theme.scrimInk; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
    }
    }

    Modal {
        anchors.fill: parent
        open: win.question !== ""
        cardWidth: 440
        title: win.words[win.question]?.title ?? ""
        onDismissed: win.close()
        Text {
            width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
            color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            text: win.stuck ? I18n.tr("Still open: {list}. Cancel to go back and save your work; going on loses what is not saved.", { list: win.names() })
                : win.closing ? I18n.tr("Closing programs…")
                : I18n.tr("Open programs are closed first, so that they can ask you to save.")
        }
        buttons: [
            TextButton {
                id: cancel
                text: I18n.tr("Cancel"); onClicked: win.close()
                KeyNavigation.right: go.visible ? go : anyway
            },
            TextButton {
                id: go
                visible: !win.closing
                on: true; text: win.words[win.question]?.go ?? ""; onClicked: win.confirm()
                KeyNavigation.left: cancel
            },
            TextButton {
                id: anyway
                visible: win.stuck
                text: win.words[win.question]?.anyway ?? ""; onClicked: win.finish()
                color: Theme.red; border.color: Theme.red
                KeyNavigation.left: cancel
            }
        ]
    }
}
