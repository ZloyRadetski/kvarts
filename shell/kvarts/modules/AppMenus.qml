import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menus of other programs, drawn as our own (kvarts-wmd, menu.rs). On every screen a window without colour, so that
// a click anywhere closes the menu; the menu itself is on the screen with the pointer. It takes no keyboard: the
// program keeps it and passes the keys on.
Scope {
    id: host
    Component.onCompleted: MenuHost.serve()

    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: win
            required property var modelData
            readonly property var request: MenuHost.request
            readonly property bool mine: !!request && request.output === modelData.name
            property var drawn: null            // the request the menu shows; stays while it fades out
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            // KWin knows this scope; kvarts-wm tells our menus by it and hides them from recordings with their window
            WlrLayershell.namespace: "tooltip"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            visible: request !== null || menu.visible
            // fading out, it lets every click through
            mask: request !== null ? null : nothing
            Region { id: nothing }

            onRequestChanged: {
                const r = MenuHost.request          // `request` and `mine` may not have followed yet
                if (r && r.output === modelData.name) {
                    drawn = r
                    told = false
                    menu.anchorHeight = r.h
                    menu.show(r.x, r.y, r.rows)
                } else {
                    drawn = null
                    menu.close()
                }
            }
            property bool told: true
            Connections {
                target: menu.Window.window
                // the first picture is on its way to the screen: from now on the program does not need its own menu
                function onFrameSwapped() { if (!win.told && win.drawn) { win.told = true; MenuHost.shown(win.drawn.menu) } }
            }
            Connections {
                target: MenuHost
                enabled: win.mine
                function onPressed(key) { menu.key(key) }
                function onFilled(id, rows) { menu.fill(r => r.id === id, rows) }
            }

            MouseArea {
                anchors.fill: parent
                enabled: win.request !== null && !win.mine
                acceptedButtons: Qt.AllButtons
                onPressed: if (win.request) MenuHost.dismiss(win.request.menu)
            }
            PopupMenu {
                id: menu
                anchors.fill: parent
                maxWidth: 460
                onUnfolding: row => { if (win.drawn) MenuHost.expand(win.drawn.menu, row.id) }
                onClosed: chosen => {
                    const r = win.drawn
                    win.drawn = null
                    if (!r) return
                    if (chosen) MenuHost.pick(r.menu, chosen.id); else MenuHost.dismiss(r.menu)
                }
            }
        }
    }
}
