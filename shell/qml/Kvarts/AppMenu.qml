pragma Singleton
import Quickshell
import QtQuick

// Global application menu bar (`com.canonical.AppMenu.Registrar` + `com.canonical.dbusmenu`) of the active window,
// provided by kvarts-wmd (`wm.sock`). Enables macOS-style top bars in extensions or panel packages.
//
//   AppMenu.watch() / AppMenu.unwatch()    start/stop tracking active window menus (needs `windows.read`)
//   AppMenu.available                      true when the active window exports a global menu
//   AppMenu.windowId                       id of the window whose menu is loaded
//   AppMenu.items                          [{ id, label, enabled, separator, icon, shortcut, has_children, children }]
//   AppMenu.refresh()                      re-fetch the active window's menu now
//   AppMenu.expand(id)                     populate lazy submenu `id` (fires `submenuReady(parentId, items)`)
//   AppMenu.trigger(id)                    activate menu item `id` (needs `windows.control`)
Singleton {
    id: root
    property int watchers: 0
    property string windowId: ""
    property var items: []
    readonly property bool available: items.length > 0
    signal submenuReady(int parentId, var items)

    function watch() {
        watchers++
        if (watchers === 1) refresh()
    }
    function unwatch() {
        watchers = Math.max(0, watchers - 1)
        if (watchers === 0) { windowId = ""; items = [] }
    }

    function refresh() {
        if (watchers <= 0) return
        Windows.send({ cmd: "app_menu_refresh" })
    }
    function expand(id) {
        if (watchers <= 0 || !windowId) return
        Windows.send({ cmd: "app_menu_expand", window: windowId, id: Number(id) })
    }
    function trigger(id) {
        if (!windowId) return
        Windows.send({ cmd: "app_menu_trigger", window: windowId, id: Number(id) })
    }
    function notifyMenuCoords() {
        if (watchers > 0) refreshDelay.restart()
    }

    function _patchChildren(list, parentId, sub) {
        let changed = false
        const out = list.map(it => {
            if (it.id === parentId) {
                changed = true
                return Object.assign({}, it, { children: sub, has_children: sub.length > 0 })
            }
            if (it.children && it.children.length > 0) {
                const nested = _patchChildren(it.children, parentId, sub)
                if (nested !== it.children) {
                    changed = true
                    return Object.assign({}, it, { children: nested })
                }
            }
            return it
        })
        return changed ? out : list
    }

    function updateMenu(winId, list) {
        if (watchers <= 0) return
        windowId = winId || ""
        items = Array.isArray(list) ? list : []
    }
    function updateSub(winId, parentId, sub) {
        if (watchers <= 0 || (winId && winId !== windowId)) return
        const list = Array.isArray(sub) ? sub : []
        items = _patchChildren(items, parentId, list)
        submenuReady(parentId, list)
    }

    Connections {
        target: Windows
        function onActiveChanged() {
            if (root.watchers > 0) refreshDelay.restart()
        }
        function onEpochChanged() {
            if (root.watchers > 0) refreshDelay.restart()
        }
    }
    // tiny debounce so rapid Alt+Tab switches do not hammer D-Bus menus of skipped windows
    Timer { id: refreshDelay; interval: 80; onTriggered: root.refresh() }
}
