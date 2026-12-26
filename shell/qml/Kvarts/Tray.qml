pragma Singleton
import Quickshell
import Quickshell.Services.SystemTray
import QtQuick

// Status-notifier tray (the icons apps put next to the clock). This is the whole API for packages:
//
//   Tray.items                       model of tray items; use it as a Repeater `model`, `modelData` is an opaque item
//   Tray.count                       number of items
//   item.id / item.title / item.icon (image source) / item.hasMenu / item.onlyMenu / item.tooltipTitle / item.tooltipDescription   read-only
//   Tray.needsAttention(item)        true while the app asks for attention
//   Tray.activate(item)              left click
//   Tray.secondaryActivate(item)     middle click
//   Tray.scroll(item, delta)         wheel over the icon (angleDelta.y)
//   Tray.menu(item)                  menu handle for Kvarts.Controls `MenuList { handle: … }`
//   Tray.nameOf(item)                what to call it in a list
//   Tray.place(item)                 where the user wants it: "bar" | "arrow" | "gone"
//   Tray.setPlace(item, place)       the same, saved (panel-parts.tray.hidden / .gone). Both also take a name from
//   Tray.putAway                     the names that are not on the bar, whether their programs run or not
//
// Today this wraps Quickshell's SystemTray; the packages only see this surface, so the implementation
// can move to a daemon without touching them.
Singleton {
    id: root
    readonly property var items: SystemTray.items
    readonly property int count: SystemTray.items.values.length

    function names(key) { return String(Config.get("panel-parts.tray." + key, "")).split(",").map(s => s.trim()).filter(s => s !== "") }
    readonly property var arrowNames: names("hidden")
    readonly property var goneNames: names("gone")
    readonly property var putAway: arrowNames.concat(goneNames)
    // Electron programs call every icon chrome_status_icon_1: only the title tells them apart. No commas: the settings are lists
    function nameOf(item) {
        const id = String(item.id || ""), title = String(item.title || item.tooltipTitle || "")
        return (/^chrome_status_icon/.test(id) || !id ? title || id : id).replace(/,/g, " ").trim()
    }
    function _is(item, name) {
        const n = name.toLowerCase()
        return (typeof item === "string" ? [item] : [nameOf(item), item.id, item.title]).some(x => String(x || "").toLowerCase() === n)
    }
    function place(item) { return goneNames.some(n => _is(item, n)) ? "gone" : arrowNames.some(n => _is(item, n)) ? "arrow" : "bar" }
    function setPlace(item, to) {
        const name = typeof item === "string" ? item : nameOf(item)
        for (const [key, at, list] of [["hidden", "arrow", arrowNames], ["gone", "gone", goneNames]]) {
            const rest = list.filter(n => !_is(item, n)), next = (to === at ? rest.concat([name]) : rest).join(",")
            if (next !== list.join(",")) Config.set("panel-parts.tray." + key, next)
        }
    }

    function needsAttention(item) { return !!item && item.status === Status.NeedsAttention }
    function activate(item) { if (item) item.activate() }
    function secondaryActivate(item) { if (item) item.secondaryActivate() }
    function scroll(item, delta) { if (item) item.scroll(delta, false) }
    function menu(item) { return item ? item.menu : null }
}
