import Quickshell
import QtQuick
import Qt.labs.folderlistmodel
import Kvarts 1.0
import "widgetGrid.js" as WidgetGrid

// What a look switcher package is given (`model`): the tab, its cards and the chosen one.
//   card: { id, title, subtitle, picture: url or "", widgets: [{ x, y, width, height } in parts of the screen],
//           colors: { paper, ink, accent }, current }
//   shots: id of a desktop card -> url of a see-through picture of its widgets; a card without one has only `widgets`
Scope {
    id: root
    property var screen
    readonly property var tabs: ["desktop", "wallpaper", "profile"]
    property string tab: tabs.indexOf(Config.get("looks.tab", "desktop")) >= 0 ? Config.get("looks.tab", "desktop") : "desktop"
    property int index: 0
    property var shots: ({})
    // the presets whose widgets are to be pictured, the ones near the chosen card first
    readonly property var pictured: presets.list.map((p, i) => ({ p: p, far: Math.abs(i - index) })).filter(o => !o.p.picture)
        .sort((a, b) => a.far - b.far).map(o => o.p)
    readonly property var cards: tab === "profile" ? profileCards : tab === "wallpaper" ? wallpaperCards : desktopCards
    signal close()

    function step(d) { if (cards.length) index = Math.max(0, Math.min(cards.length - 1, index + d)) }
    function cycleTab(d) { setTab(tabs[(tabs.indexOf(tab) + d + tabs.length) % tabs.length]) }
    function setTab(t) {
        if (tabs.indexOf(t) < 0 || t === tab) return
        tab = t
        choose()
    }
    function apply() {
        const card = cards[index]
        if (!card) return
        if (tab === "profile") {
            if (!card.current) Config.useProfile(card.id)
        } else if (tab === "wallpaper") {
            const screens = Config.get("looks.all_monitors", false) ? Array.from(Quickshell.screens) : [screen]
            if (!card.current) for (const s of screens) Config.set("wallpaper.path", card.id, s)
        } else {
            const preset = presets.list.find(p => p.id === card.id)
            const screens = Config.get("looks.all_monitors", false) ? Array.from(Quickshell.screens) : [screen]
            if (preset) for (const s of screens) presets.put(s, preset.values, null)
        }
        close()
    }

    // ---- the cards
    function choose() { index = Math.max(0, cards.findIndex(c => c.current)) }
    Component.onCompleted: choose()
    onCardsChanged: index = Math.max(0, Math.min(cards.length - 1, index))

    Presets { id: presets }
    function url(path) { return path ? "file://" + String(path).split("/").map(encodeURIComponent).join("/") : "" }

    readonly property string panelKey: "panels." + Config.get("slots.panel.package", "kvarts", screen)
    readonly property var grid: screen ? WidgetGrid.geometry(screen.width, screen.height, Config.get(panelKey + ".position", "bottom", screen),
        Config.get(panelKey + ".thickness", 48, screen) + Config.get(panelKey + ".edge_gap", 8, screen), 24) : null
    function places(json) {
        if (!grid) return []
        try {
            return JSON.parse(json || "[]").map(e => {
                const r = WidgetGrid.rect(grid, e)
                return { x: r.x / screen.width, y: r.y / screen.height, width: r.width / screen.width, height: r.height / screen.height }
            })
        } catch (e) { return [] }
    }
    // is this preset what the screen shows now? (the settings of the widgets are not compared)
    function shows(values) {
        return Object.keys(presets.keys).every(k => k === "widget.options" || !(k in values) || String(values[k]) === String(Config.get(k, presets.keys[k], screen)))
    }
    readonly property var desktopCards: presets.list.map(p => {
        const widgets = places(p.values["desktop.widgets"])
        return {
            id: p.id, title: p.name, subtitle: I18n.tr("Widgets: {n}", { n: widgets.length }),
            picture: url(p.picture || p.values["wallpaper.path"]), widgets: p.picture ? [] : widgets,      // its own picture is shown as it is
            colors: { paper: String(Theme.paper), ink: String(Theme.inkBright), accent: String(Theme.accent) },
            current: shows(p.values)
        }
    })
    // ---- the wallpapers: the built-in ones and the user's own
    FolderListModel { id: wallsBuiltin; folder: "file://" + Quickshell.env("HOME") + "/.local/share/kvarts/builtin/wallpapers"
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.avif", "*.JPG", "*.PNG"]; showDirs: false; sortField: FolderListModel.Name }
    FolderListModel { id: wallsOwn; folder: "file://" + Quickshell.env("HOME") + "/.local/share/wallpapers"
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.avif", "*.JPG", "*.PNG"]; showDirs: false; sortField: FolderListModel.Name }
    readonly property string wallpaperNow: String(Config.get("wallpaper.path", "", screen)).trim()
    readonly property var wallpaperCards: {
        const out = []
        for (const m of [wallsBuiltin, wallsOwn]) {
            for (let i = 0; i < m.count; i++) {
                const path = m.get(i, "filePath")
                out.push({
                    id: path, title: String(m.get(i, "fileBaseName")), subtitle: "",
                    picture: url(path), widgets: [],
                    colors: { paper: String(Theme.paper), ink: String(Theme.inkBright), accent: String(Theme.accent) },
                    current: path === wallpaperNow
                })
            }
        }
        return out
    }
    readonly property var profileCards: Config.profileCards.map(p => ({
        id: p.name, title: p.name, subtitle: p.theme,
        picture: url(p.picture || (screen && p.screens[screen.name]) || p.wallpaper), widgets: [],
        colors: { paper: ColorPick.qml(p.colors.paper) || "#202020", ink: ColorPick.qml(p.colors.ink) || "#d0d0d0", accent: ColorPick.qml(p.colors.accent) || "#ffffff" },   // data: for a preset that names no colours
        current: p.name === Config.profile
    }))
}
