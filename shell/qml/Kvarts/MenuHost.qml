pragma Singleton
import Quickshell
import QtQuick

// The menus of other programs, for the desktop's shell only (modules/AppMenus.qml): after serve() `request` is the menu
// to draw, { menu, output, x, y, w, h, rows }, null: nothing. kvarts-wmd lets the desktop's process draw and nobody else.
Singleton {
    id: root
    property bool serving: false
    property var request: null
    signal pressed(string key)          // the program has the keyboard: what was pressed there, as PopupMenu.key() takes it
    signal filled(int id, var rows)     // what the submenu of the `lazy` row `id` holds, after expand()
    function expand(menu, id) { socket.send({ cmd: "expand", menu: menu, id: id }) }
    function serve() { serving = true }
    function shown(menu) { socket.send({ cmd: "shown", menu: menu }) }
    function pick(menu, id) { root.request = null; socket.send({ cmd: "pick", menu: menu, id: id }) }
    function dismiss(menu) { root.request = null; socket.send({ cmd: "dismissed", menu: menu }) }

    KvartsSocket {
        id: socket
        name: "menu"
        wanted: root.serving
        // the daemon is gone, and with it the program that asked
        onConnectedChanged: { if (connected) send({ cmd: "host" }); else root.request = null }
        // icons of programs come from the icon theme, in their own colours
        function look(rows) {
            for (const r of rows) { if (r.icon) { r.appIcon = r.icon; delete r.icon } if (r.submenu) look(r.submenu) }
            return rows
        }
        onMessage: e => {
            if (e.type === "show") { e.rows = look(e.rows); root.request = e }
            else if (!root.request || e.menu !== root.request.menu) return
            else if (e.type === "rows") root.filled(e.id, look(e.rows))
            else if (e.type === "press") root.pressed(e.key)
            else if (e.type === "hide") root.request = null
        }
    }
}
