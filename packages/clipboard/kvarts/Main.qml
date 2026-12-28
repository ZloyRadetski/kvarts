import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The clipboard history of the `clipboard` slot (Super+V). Type to search, arrows choose, Enter puts the
// item on the clipboard (then paste with Ctrl+V), Ctrl+Delete forgets it, Ctrl+P pins it; Esc, or another window
// taking the focus, closes it. What was forgotten can be taken back for a while, from the message at the bottom.
// It is a real window, not a layer of the shell: KWin moves it, resizes it, takes it to another screen and closes
// it with the user's own bindings (Super + mouse buttons, the window menu…), so nothing here copies them. Drag the
// title to move it, an edge or a corner to resize it. The KWin script kvarts-wm finds it by its title: it has no
// frame, stays above, is left out of the taskbar and the switcher, opens on the screen with the pointer and
// keeps its place and size per screen.
FloatingWindow {
    id: win
    title: "kvarts-clipboard"       // what kvarts-wm looks for: keep in step with kwin/scripts/kvarts-wm
    color: "transparent"
    implicitWidth: 460; implicitHeight: 560
    minimumSize: Qt.size(320, 240)
    visible: Shell.isOpen("clipboard")

    property int current: 0
    property point pointer: Qt.point(-1, -1)
    readonly property string needle: field.text.trim().toLowerCase()
    // pinned first, then by time (the daemon keeps the list newest first)
    readonly property var shown: {
        const all = Clipboard.items.filter(it => needle === "" || it.text.toLowerCase().indexOf(needle) >= 0)
        return all.filter(it => it.pinned).concat(all.filter(it => !it.pinned))
    }

    function close() { Shell.close("clipboard") }
    // closed by KWin (Super + middle click, Alt+F4, the window menu): the same as Esc
    onClosed: close()
    // another window took the focus: it was a click beside it
    property bool wasActive: false
    readonly property bool active: card.Window.active
    onActiveChanged: { if (active) wasActive = true; else if (wasActive && Shell.isOpen("clipboard")) close() }
    onVisibleChanged: { wasActive = false; if (visible) field.focusNow() }

    // what a row shows for files: their names
    function names(uris) {
        const l = uris.split(/\r?\n/).filter(x => x.trim() !== "").map(x => { try { return decodeURIComponent(x.replace(/^file:\/\//, "")).split("/").filter(p => p).pop() } catch (e) { return x } })
        return l.slice(0, 3).join(", ") + (l.length > 3 ? " +" + (l.length - 3) : "")
    }
    function pick(it) { if (!it) return; Clipboard.copy(it); close() }
    function step(d) { if (shown.length > 0) { current = Math.max(0, Math.min(shown.length - 1, current + d)); list.positionViewAtIndex(current, ListView.Contain) } }
    function forget(it) { Clipboard.remove(it); offer(I18n.tr("Removed")) }
    function clear() { Clipboard.clear(); offer(I18n.tr("Cleared")) }
    function offer(words) { notice.say(words, I18n.tr("Undo"), "Ctrl+Z"); late.restart() }
    function ago(t) {
        const s = Math.max(0, Math.floor(Date.now() / 1000 - t))
        if (s < 60) return I18n.tr("just now")
        if (s < 3600) return I18n.tr("{m} min ago", { m: Math.floor(s / 60) })
        if (s < 86400) return I18n.tr("{h} h ago", { h: Math.floor(s / 3600) })
        return I18n.tr("{d} d ago", { d: Math.floor(s / 86400) })
    }
    onShownChanged: current = Math.min(current, Math.max(0, shown.length - 1))

    Connections {
        target: Shell
        function onClipboardChanged() {
            if (!Shell.isOpen("clipboard")) return
            field.text = ""; win.current = 0; win.pointer = Qt.point(-1, -1)
            field.focusNow()
        }
    }

    // Ctrl+P pins, Ctrl+Delete forgets: the field keeps the plain keys for typing
    Shortcut { sequence: "Ctrl+P"; enabled: Shell.isOpen("clipboard"); onActivated: { const it = win.shown[win.current]; if (it) Clipboard.pin(it, !it.pinned) } }
    Shortcut { sequence: "Ctrl+Delete"; enabled: Shell.isOpen("clipboard"); onActivated: { const it = win.shown[win.current]; if (it) win.forget(it) } }

    Surface {
        material: "menu"
        id: card
        anchors.fill: parent
        // from a button, too; the field has its own
        Keys.onEscapePressed: win.close()

        // the edges and corners resize it, through KWin
        component Grip: MouseArea {
            property int edges: 0
            cursorShape: (edges & (Qt.LeftEdge | Qt.RightEdge)) && (edges & (Qt.TopEdge | Qt.BottomEdge))
                         ? ((edges === (Qt.LeftEdge | Qt.TopEdge) || edges === (Qt.RightEdge | Qt.BottomEdge)) ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor)
                         : (edges & (Qt.LeftEdge | Qt.RightEdge) ? Qt.SizeHorCursor : Qt.SizeVerCursor)
            onPressed: win.startSystemResize(edges)
        }
        Grip { edges: Qt.RightEdge; anchors { right: parent.right; top: parent.top; bottom: parent.bottom; topMargin: 14; bottomMargin: 14 } width: 6 }
        Grip { edges: Qt.LeftEdge; anchors { left: parent.left; top: parent.top; bottom: parent.bottom; topMargin: 14; bottomMargin: 14 } width: 6 }
        Grip { edges: Qt.BottomEdge; anchors { bottom: parent.bottom; left: parent.left; right: parent.right; leftMargin: 14; rightMargin: 14 } height: 6 }
        Grip { edges: Qt.TopEdge; anchors { top: parent.top; left: parent.left; right: parent.right; leftMargin: 14; rightMargin: 14 } height: 6 }
        Grip { edges: Qt.RightEdge | Qt.BottomEdge; anchors { right: parent.right; bottom: parent.bottom } width: 14; height: 14 }
        Grip { edges: Qt.LeftEdge | Qt.TopEdge; anchors { left: parent.left; top: parent.top } width: 14; height: 14 }
        Grip { edges: Qt.RightEdge | Qt.TopEdge; anchors { right: parent.right; top: parent.top } width: 14; height: 14 }
        Grip { edges: Qt.LeftEdge | Qt.BottomEdge; anchors { left: parent.left; bottom: parent.bottom } width: 14; height: 14 }

        Item {
            id: head
            x: 16; y: 12; width: parent.width - 32; height: 30
            // the title moves the window, through KWin (and with it, to another screen)
            MouseArea {
                anchors.fill: parent; cursorShape: Qt.OpenHandCursor
                onPressed: win.startSystemMove()
            }
            Text { anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("Clipboard"); color: Theme.inkBright
                   font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold
                   font.letterSpacing: Theme.track; font.capitalization: Theme.caps }
            TextButton { anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                         text: I18n.tr("Clear unpinned"); visible: Clipboard.items.some(i => !i.pinned); onClicked: { win.clear(); field.focusNow() } }
        }
        Field {
            id: field
            x: 16; anchors.top: head.bottom; anchors.topMargin: 6; width: parent.width - 32
            placeholder: I18n.tr("Search the history")
            onTextChanged: win.current = 0
            Keys.onUpPressed: win.step(-1)
            Keys.onDownPressed: win.step(1)
            Keys.onEscapePressed: win.close()
            // while the notice says something was removed, Ctrl+Z brings it back rather than undoing the typing
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier) && notice.open) {
                    notice.dismiss(); Clipboard.undo(); e.accepted = true
                }
            }
            onAccepted: win.pick(win.shown[win.current])
        }

        ListView {
            id: list
            anchors { left: parent.left; right: parent.right; top: field.bottom; bottom: hints.top; margins: 8; topMargin: 12 }
            clip: true; spacing: 4; boundsBehavior: Flickable.StopAtBounds
            model: win.shown
            delegate: Surface {
                id: row
                required property var modelData
                required property int index
                readonly property bool on: win.current === index
                width: list.width; height: 66; radius: Theme.radius * Style.tile.radius
                // the row Enter takes: raised, with a bright border
                color: on ? Style.row.on.fill : "transparent"
                Accessible.role: Accessible.ListItem
                Accessible.name: (modelData.kind === "image" ? I18n.tr("Picture") : modelData.kind === "files" ? win.names(modelData.text) : modelData.text.slice(0, 200))
                                 + (modelData.pinned ? ", " + I18n.tr("pinned") : "")
                Accessible.selected: on
                Accessible.onPressAction: win.pick(modelData)
                border.color: on ? Style.tile.on.line : "transparent"; border.width: Style.tile.on.line_width
                Image {
                    id: pic
                    visible: row.modelData.kind === "image"
                    anchors { left: parent.left; leftMargin: 12; top: parent.top; topMargin: 6; bottom: parent.bottom; bottomMargin: 18 }
                    width: list.width - 130
                    source: visible ? "file://" + row.modelData.path : ""
                    sourceSize.height: 96; fillMode: Image.PreserveAspectFit; horizontalAlignment: Image.AlignLeft; asynchronous: true; cache: false
                }
                Cut { visible: pic.visible && pic.status === Image.Ready; x: pic.x; y: pic.y; width: pic.paintedWidth; height: pic.paintedHeight
                      hole: true; size: Theme.rTag; fill: row.on ? Style.row.on.fill : Theme.paper; line: Theme.plate }
                Text {
                    visible: row.modelData.kind !== "image"
                    anchors { left: parent.left; right: tools.left; leftMargin: 12; rightMargin: 8; top: parent.top; topMargin: 7 }
                    text: row.modelData.kind === "files" ? "⧉ " + win.names(row.modelData.text) : row.modelData.text.replace(/\s+/g, " ").trim(); color: row.on ? Theme.inkBright : Theme.ink; elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap
                    font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                Text { anchors { left: parent.left; leftMargin: 12; bottom: parent.bottom; bottomMargin: 6 }
                       text: (row.modelData.pinned ? "★ " : "") + win.ago(row.modelData.time); color: row.on ? Theme.dim : Theme.faint
                       font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
                Row {
                    id: tools
                    anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    spacing: 12; visible: row.on || hover.containsMouse
                    Repeater {
                        model: [{ t: row.modelData.pinned ? I18n.tr("Unpin") : I18n.tr("Pin"), pin: true }, { t: I18n.tr("Delete"), pin: false }]
                        // plain words: two framed buttons in every row would be louder than what was copied
                        Text {
                            required property var modelData
                            function run() { modelData.pin ? Clipboard.pin(row.modelData, !row.modelData.pinned) : win.forget(row.modelData) }
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.t
                            Accessible.onPressAction: run()
                            text: modelData.t; color: tip.containsMouse ? Theme.inkBright : Theme.dim
                            font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.capitalization: Theme.caps; font.underline: tip.containsMouse
                            MouseArea { id: tip; anchors { fill: parent; margins: -4 } hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                        onClicked: parent.run() }
                        }
                    }
                }
                MouseArea {
                    id: hover
                    anchors { left: parent.left; top: parent.top; bottom: parent.bottom; right: tools.left }
                    hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    // the window appears under a resting pointer: only a pointer that moves chooses
                    onPositionChanged: mouse => {
                        const p = mapToItem(null, mouse.x, mouse.y)
                        if (win.pointer.x >= 0 && (p.x !== win.pointer.x || p.y !== win.pointer.y)) win.current = row.index
                        win.pointer = p
                    }
                    onClicked: win.pick(row.modelData)
                }
            }
            Text {
                anchors.centerIn: parent; visible: win.shown.length === 0
                text: Clipboard.items.length === 0 ? I18n.tr("Nothing copied yet") : I18n.tr("Nothing found")
                color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
        }

        Text {
            id: hints
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 16; rightMargin: 16; bottomMargin: 10 }
            text: I18n.tr("Enter copy · Ctrl+P pin · Ctrl+Delete delete · Esc close")
            wrapMode: Text.Wrap; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
        }
        Notice {
            id: notice
            anchors { horizontalCenter: parent.horizontalCenter; bottom: hints.top; bottomMargin: 8 }
            onActed: { Clipboard.undo(); field.focusNow() }
            // the daemon keeps it no longer than this
            Timer { id: late; interval: 30000; onTriggered: notice.dismiss() }
        }
    }
}
