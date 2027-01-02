pragma Singleton
import Quickshell
import QtQuick

// Virtual desktops as reported by kvarts-wmd (`wm.sock`).
//
//   Workspaces.list                         [{ id, name, index }]
//   Workspaces.current                      id of the active desktop ("" until known)
//   Workspaces.count                        number of desktops
//   Workspaces.currentIndex                 0-based index of the active desktop (-1 when unknown)
//   Workspaces.active                       current desktop object { id, name, index } or null
//   Workspaces.switchTo(idOrIndex)          switch desktop (needs `windows.control`)
//   Workspaces.next() / previous()          step through desktops (needs `windows.control`)
//   Workspaces.moveWindow(winId, target)    move window to desktop id/index, or "" for all desktops (`windows.control`)
//   Workspaces.windowsOn(idOrIndex)         taskbar windows present on that desktop (needs `windows.read`)
Singleton {
    id: root
    property var list: []
    property string current: ""
    readonly property int count: list.length
    readonly property int currentIndex: list.findIndex(d => d.id === current)
    readonly property var active: list.find(d => d.id === current) || null

    function update(cur, desktops) {
        current = cur || ""
        list = Array.isArray(desktops) ? desktops : []
    }

    function _resolveId(idOrIndex) {
        if (typeof idOrIndex === "number") {
            const d = list[idOrIndex]
            return d ? d.id : ""
        }
        return String(idOrIndex || "")
    }

    function switchTo(idOrIndex) {
        const id = _resolveId(idOrIndex)
        if (id) Windows.send({ cmd: "switch_desktop", id: id })
    }

    function next() {
        if (list.length < 2) return
        const idx = currentIndex >= 0 ? (currentIndex + 1) % list.length : 0
        switchTo(idx)
    }

    function previous() {
        if (list.length < 2) return
        const idx = currentIndex >= 0 ? (currentIndex + list.length - 1) % list.length : 0
        switchTo(idx)
    }

    function moveWindow(winId, idOrIndex) {
        if (!winId) return
        if (idOrIndex === "" || idOrIndex === null || idOrIndex === undefined) {
            Windows.send({ cmd: "move_to_desktop", id: String(winId), desktop: "" })
            return
        }
        const id = _resolveId(idOrIndex)
        if (!id) return
        Windows.send({ cmd: "move_to_desktop", id: String(winId), desktop: id })
    }

    function windowsOn(idOrIndex) {
        const id = _resolveId(idOrIndex)
        if (!id) return []
        return Windows.taskbar.filter(w => !w.desktops || w.desktops.length === 0 || w.desktops.indexOf(id) >= 0)
    }
}
