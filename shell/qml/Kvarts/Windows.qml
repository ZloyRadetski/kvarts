pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Windows as reported by kvarts-wmd (wm.sock). The same socket also carries the keyboard layouts: they go to
// Keyboard, which sends its commands back through send().
Singleton {
    id: root
    property int epoch: 0             // +1 at every (re)connect to kvarts-wmd: it forgot what it was told
    // [{id,title,app,pid,minimized,attention,skip_taskbar,output,hidden,...}]; hidden = left out of screen shares, by
    // "window" (by hand), "app" (the list of programs) or "vault" (a password manager), absent = visible
    readonly property var windows: maskTitles ? reported.map(w => w.hidden ? Object.assign({}, w, { title: programName(w.app) }) : w) : reported
    property var reported: []         // as kvarts-wmd sent them
    // the panel is in the picture even when the window is not: its title must not tell what is in it
    readonly property bool maskTitles: Config.get("privacy.hide_titles", true)
    readonly property bool isPolkit: slot === "polkit"
    function programName(app) { if (isPolkit) return app; const e = Apps.entry(app); return e && e.name ? e.name : app }
    property string active: ""
    // Geometry helpers for extensions and overlays (`windows.read` permission):
    // KWin's kvarts-wm script already throttles frameGeometry updates to 60 ms during drags.
    function _rectOf(w) {
        if (!w) return null
        return {
            id: w.id || "",
            app: w.app || "",
            title: w.title || "",
            output: w.output || "",
            x: Number(w.x) || 0,
            y: Number(w.y) || 0,
            w: Number(w.w) || 0,
            h: Number(w.h) || 0,
            minimized: Boolean(w.minimized),
            maximized: Boolean(w.maximized),
            fullscreen: Boolean(w.fullscreen),
            active: w.id === root.active
        }
    }
    readonly property var activeWindow: active ? (windows.find(w => w.id === active) || null) : null
    readonly property var activeGeometry: _rectOf(activeWindow)
    function geometryOf(id) { return id ? _rectOf(windows.find(w => w.id === id)) : null }
    function visibleOn(screen) {
        const name = Config.screenName(screen)
        return taskbar.filter(w => !w.minimized && (!name || w.output === name)).map(w => _rectOf(w))
    }
    signal geometryChanged(string id, var rect)
    // at login: where the windows of the last session will come up in a moment ([{app,output,x,y,w,h,...}], else empty).
    // A bar that takes its shape from the windows can start in the shape it is going to have.
    property var expected: []
    property bool known: false        // the window list has arrived
    property string pointerOutput: ""    // the screen the pointer is on ("" = unknown)
    readonly property bool connected: sock.connected
    readonly property string slot: Quickshell.env("KVARTS_SLOT") || ""

    readonly property var taskbar: windows.filter(w => !w.skip_taskbar)
    function norm(x) { return String(x || "").toLowerCase().replace(/\.desktop$/, "") }
    // pinned launchers (services/Apps.qml) always take the first slots, running or not; other apps follow in
    // order of first appearance. Slot N is what Meta+N activates.
    // Programs the user hid (`barHides`) are left out, except while one asks for attention.
    readonly property var groups: allGroups.filter(g => !barHides(g.app) || g.windows.some(w => w.attention))
    readonly property var allGroups: {
        if (isPolkit) return []
        const order = [], map = {}
        for (const p of Apps.pinned) {
            const k = norm(p)
            if (!map[k]) { map[k] = { app: p, windows: [], pinned: true }; order.push(map[k]) }
        }
        for (const w of taskbar) {
            let k = norm(w.app || w.title)
            // a window may not be named after its desktop file (StartupWMClass says whose it is): it joins that pin
            if (!map[k]) { const e = Apps.entry(w.app), id = e ? norm(e.id) : ""; if (map[id]) k = id }
            if (!map[k]) { map[k] = { app: w.app || w.title, windows: [], pinned: false }; order.push(map[k]) }
            map[k].windows.push(w)
        }
        // an application that is starting has its place before its window comes
        for (const k in launching) if (!map[k]) { map[k] = { app: launching[k].app, windows: [], pinned: false }; order.push(map[k]) }
        // your own arrangement (drag the icons) wins; what it does not mention keeps its place after the rest
        const rank = k => { const i = Apps.order.indexOf(k); return i < 0 ? 1e6 : i }
        return order.map((g, i) => ({ g, i })).sort((a, b) => (rank(norm(a.g.app)) - rank(norm(b.g.app))) || (a.i - b.i)).map(e => e.g)
    }

    // Applications being started (by any slot): group key -> { app, until }. One leaves when its window appears or comes
    // to the front, or after `launchTimeout`: a program may show no window at all, or fail.
    property var launching: ({})
    readonly property int launchTimeout: 20000
    function isLaunching(app) { return launching[norm(app)] !== undefined }
    // the key of the group a window or desktop-file id belongs to (the same rules as in `groups`)
    function keyOf(app) {
        const k = norm(app), e = Apps.entry(app), id = e ? norm(e.id) : ""
        if (Apps.pinned.some(p => norm(p) === k)) return k
        for (const p of Apps.pinned) { const pe = Apps.entry(p); if (id && (norm(p) === id || (pe && norm(pe.id) === id))) return norm(p) }
        for (const w of taskbar) { const we = Apps.entry(w.app); if (norm(w.app) === k || (id && we && norm(we.id) === id)) return norm(w.app) }
        return k
    }
    function endLaunch(key) {
        if (launching[key] === undefined) return
        const l = Object.assign({}, launching)
        delete l[key]
        launching = l
    }
    // `opened`: a new window, not one that only came to the front
    function launchSeen(w, opened) {
        const keys = Object.keys(launching)
        if (!keys.length || !w || w.skip_taskbar) return
        const e = Apps.entry(w.app), mine = [norm(w.app), e ? norm(e.id) : ""]
        const hit = keys.find(k => { const le = Apps.entry(launching[k].app); return mine.indexOf(k) >= 0 || (le && mine.indexOf(norm(le.id)) >= 0) })
        if (hit) endLaunch(hit)
        // a window that does not say whose it is: with one application starting, it is that one's
        else if (opened && keys.length === 1) endLaunch(keys[0])
    }
    Connections {
        target: Shell
        function onLaunched(app) {
            const l = Object.assign({}, root.launching)
            l[root.keyOf(app)] = { app, until: Date.now() + root.launchTimeout }
            root.launching = l
        }
    }
    Timer {
        interval: 1000; repeat: true
        running: Object.keys(root.launching).length > 0
        onTriggered: { const now = Date.now(); for (const k in root.launching) if (root.launching[k].until <= now) root.endLaunch(k) }
    }

    // drop the task `key` at slot `to`: the arrangement is saved for every app currently shown
    function moveGroup(key, to) {
        const keys = groups.map(g => norm(g.app)), from = keys.indexOf(key)
        if (from < 0 || to < 0 || to >= keys.length || from === to) return
        keys.splice(from, 1); keys.splice(to, 0, key)
        // hidden ones are not in the row, but keep their rank for when they come back
        for (const k of Apps.order) if (barHides(k) && !keys.includes(k)) keys.splice(Math.min(keys.length, Apps.order.indexOf(k)), 0, k)
        Apps.saveOrder(keys)
    }

    // Stable list of group keys for the taskbar Repeater. Windows.groups is rebuilt on every window
    // event (geometry, title…); feeding it to a Repeater would recreate every delegate and replay
    // their animations. This model is only touched when a group appears, disappears or moves.
    readonly property ListModel groupKeys: ListModel {}
    readonly property var groupMap: {
        const m = new Map()
        for (const g of groups) { const k = norm(g.app); if (!m.has(k)) m.set(k, g) }
        return m
    }
    function group(key) { return groupMap.get(key) }
    onGroupsChanged: {
        if (isPolkit) return
        const keys = groups.map(g => norm(g.app)), m = groupKeys
        for (let i = 0; i < keys.length; i++) {
            if (i < m.count && m.get(i).key === keys[i]) continue
            let j = -1
            for (let k = i + 1; k < m.count; k++) if (m.get(k).key === keys[i]) { j = k; break }
            if (j >= 0) m.move(j, i, 1); else m.insert(i, { key: keys[i] })
        }
        while (m.count > keys.length) m.remove(m.count - 1)
    }
    Component.onCompleted: if (!isPolkit) groupsChanged()

    // resolved icon file paths from kvarts-wmd (theme, .desktop, AppImage .DirIcon, Wine .exe), keyed by normalized app/id.
    // Mutated only when an entry actually changes so window geometry/title ticks do not invalidate every AppIcon.
    property var ownIcons: ({})
    function syncOwnIcons() {
        if (isPolkit) return
        const m = {}
        for (const w of windows) {
            if (!w.icon) continue
            const k = norm(w.app)
            if (k) m[k] = w.icon
            const wc = norm(w.wm_class)
            if (wc && !m[wc]) m[wc] = w.icon
            const wn = norm(w.wm_name)
            if (wn && !m[wn]) m[wn] = w.icon
            if (!k) {
                const t = norm(w.title)
                if (t && !m[t]) m[t] = w.icon
            }
            const e = Apps.entry(w.app)
            const id = e ? norm(e.id) : ""
            if (id && !m[id]) m[id] = w.icon
        }
        const prev = ownIcons
        const keys = Object.keys(m)
        if (keys.length === Object.keys(prev).length && keys.every(k => prev[k] === m[k])) return
        ownIcons = m
    }
    onWindowsChanged: syncOwnIcons()
    function iconFor(app) { return ownIcons[norm(app)] || "" }
    function iconOf(g) {
        if (!g || !g.windows) return ""
        const w = g.windows.find(x => !!x.icon)
        return w ? w.icon : ""
    }
    function launch(app) { Apps.launch(app) }

    // Pictures of windows: ask with requestThumbnails(ids), read thumbnails[id] (a file URL, absent
    // until the first picture arrives). Ask again to refresh.
    property var thumbnails: ({})
    function requestThumbnails(ids) { if (ids.length) send({ cmd: "thumbs", ids }) }
    function setThumbnail(id, url) {
        const t = Object.assign({}, thumbnails)
        if (url) t[id] = url; else delete t[id]
        thumbnails = t
    }

    // Leave windows out of screen shares, recordings and screenshots, or show them again. The package needs "privacy".
    // `look`: what others see instead, "absent" | "black" | "blur"; without it as before or as the settings say
    function hide(ids, on, look) { if (ids.length) send(look ? { cmd: "hide", ids, on, look } : { cmd: "hide", ids, on }) }
    function lookName(look) { return look === "black" ? I18n.tr("black") : look === "blur" ? I18n.tr("blurred") : I18n.tr("nothing in its place") }
    // the same for every window of a program, from its first frame on
    function _same(a, app) { const x = Apps.entry(a), y = Apps.entry(app); return norm(a) === norm(app) || (!!x && !!y && x.id === y.id) }
    function hidesApp(app) { return Config.get("privacy.hidden_apps", []).some(a => _same(a, app)) }
    function hideApp(app, on) {
        const hidden = Config.get("privacy.hidden_apps", []), shown = Config.get("privacy.shown_apps", [])
        const rest = hidden.filter(a => !_same(a, app))
        if (on || rest.length !== hidden.length) Config.set("privacy.hidden_apps", on ? rest.concat([String(app).replace(/\.desktop$/, "")]) : rest)
        const others = shown.filter(a => !_same(a, app))
        if (on && others.length !== shown.length) Config.set("privacy.shown_apps", others)
    }

    // programs that are not on the taskbar (taskbar.hidden_apps); their windows stay open
    readonly property var barHidden: Config.get("taskbar.hidden_apps", [])
    function barHides(app) { return barHidden.length > 0 && barHidden.some(a => _same(a, app)) }
    function hideFromBar(app, on) {
        const rest = barHidden.filter(a => !_same(a, app))
        Config.set("taskbar.hidden_apps", on ? rest.concat([String(app).replace(/\.desktop$/, "")]) : rest)
    }

    // SIGKILL every process behind these windows (kvarts-wmd does it)
    function kill(ws) { const ids = ws.map(w => w.id); if (ids.length) send({ cmd: "kill", ids }) }
    function send(cmd) { sock.send(cmd) }
    // the eyedropper: the user clicks a point of the screen; answered with colorPicked("#rrggbb", or "" if cancelled)
    signal colorPicked(string color)
    function pickColor() { sock.send({ cmd: "pick_color" }) }
    function activate(id) { Shell.close("launcher"); send({ cmd: "activate", id }) }
    function close(id) { send({ cmd: "close", id }) }
    function minimize(id) { send({ cmd: "minimize", id }) }
    function restore(id) { send({ cmd: "restore", id }) }
    // where a task's icon is on `output` (pixels from its corner): minimising windows fly there
    function iconAt(ids, output, x, y, w, h) { if (ids.length && output) send({ cmd: "icon", ids, output, x, y, w, h }) }

    // Where the inside of one of our own windows is, over all screens: {x, y}; null = not known. Wayland tells a window
    // only where the pointer is in it. The frame has the title bar on top and the same edge on the other sides.
    function placeOf(win) {
        if (!win) return null
        const own = reported.filter(w => w.pid === Quickshell.processId && w.title === win.title && !w.minimized)
        const w = own.find(o => o.id === active) || own[0]
        if (!w) return null
        const edge = Math.max(0, (w.w - win.width) / 2)
        return { x: w.x + edge, y: w.y + w.h - win.height - edge }
    }
    // click on a task group: focus it, cycle if several, minimize if it is the only active one
    function toggleGroup(g) {
        Shell.close("launcher")      // a click on the taskbar under an open launcher
        const ws = g.windows
        if (ws.length === 0) { launch(g.app); return }
        const cur = ws.findIndex(w => w.id === active)
        if (ws.length === 1) { cur >= 0 ? minimize(ws[0].id) : activate(ws[0].id) }
        else activate(ws[(cur + 1) % ws.length].id)
    }

    // something is being dragged to a task: only ever bring it forward (or start it), never minimize
    function raiseGroup(g) {
        const ws = g.windows
        if (ws.length === 0) { launch(g.app); return }
        activate((ws.find(w => w.attention) || ws.find(w => w.id === active) || ws[0]).id)
    }

    // Bring the program known by one of these names (desktop id, application name, icon) to the front, or start it.
    // `told` = the program has just been asked to do it itself: it is given a moment, and picks its window.
    property var wanted: null
    function show(names, told) {
        wanted = { names: names.filter(n => !!n), tries: 0 }
        showT.interval = told ? 400 : 1
        showT.restart()
    }
    function windowsOf(names) {
        const want = []
        for (const n of names) {
            const e = Apps.find(n)
            for (const x of [norm(n), norm(n).split(".").pop(), e ? norm(e.id) : ""]) if (x && want.indexOf(x) < 0) want.push(x)
        }
        return taskbar.filter(w => { const a = norm(w.app); return want.indexOf(a) >= 0 || want.indexOf(a.split(".").pop()) >= 0 })
    }
    Timer {
        id: showT
        onTriggered: {
            // a process that only now asks for the windows has not been told about them yet
            if (!root.known && root.wanted.tries++ < 10) { interval = 100; restart(); return }
            const q = root.wanted, ws = root.windowsOf(q.names)
            if (ws.some(w => w.id === root.active)) return
            // the one asking for attention is the one the program tried to raise
            if (ws.length) { root.activate((ws.find(w => w.attention) || ws[0]).id); return }
            const found = q.names.map(n => Apps.find(n)).find(e => !!e)
            if (found) Apps.run(found)
        }
    }

    // a global shortcut fired; every slot process hears it, one of them may act
    signal shortcut(string name, string output)

    // the user's own binding for moving, resizing or closing a window was used on a layer window: see WindowDrag
    signal surface(int serial, string act, real x, real y, string output)

    // every field, so that a new one of the daemon's is not forgotten here
    function sameWindow(a, b) {
        const keys = Object.keys(b)
        if (keys.length !== Object.keys(a).length) return false
        return keys.every(k => a[k] === b[k] || (typeof a[k] === "object" && JSON.stringify(a[k]) === JSON.stringify(b[k])))
    }

    function handle(e) {
        if (e.type === "shortcuts") { if (!isPolkit) Shortcuts.update(e.groups); return }
        if (e.type === "icons") { if (!isPolkit) Icons.refresh(); return }
        if (e.type === "brightness") { if (!isPolkit) Brightness.update(e.displays); return }
        if (e.type === "snapshot") { known = true; epoch++; reported = e.windows; active = e.active; pointerOutput = e.pointer || ""; expected = e.expected || []; Keyboard.update(e.current_layout, e.layouts); Workspaces.update(e.current_desktop || "", e.desktops || []) }
        else if (e.type === "layouts") Keyboard.update(e.current, e.layouts)
        else if (e.type === "desktops") Workspaces.update(e.current || "", e.desktops || [])
        else if (e.type === "app_menu") { if (!isPolkit) AppMenu.updateMenu(e.window || "", e.items || []) }
        else if (e.type === "app_menu_sub") { if (!isPolkit) AppMenu.updateSub(e.window || "", e.parent || 0, e.items || []) }
        else if (e.type === "upsert") {
            const i = reported.findIndex(w => w.id === e.window.id)
            // an event that changes nothing must not rebuild the list (and everything derived from it)
            if (i >= 0 && sameWindow(reported[i], e.window)) return
            const n = reported.slice(), was = i >= 0 ? reported[i] : null
            if (i >= 0) n[i] = e.window; else n.push(e.window)
            reported = n
            if (!was || was.x !== e.window.x || was.y !== e.window.y || was.w !== e.window.w || was.h !== e.window.h || was.output !== e.window.output) {
                root.geometryChanged(e.window.id, root._rectOf(e.window))
            }
            if (!isPolkit && e.window.id === root.active && (!was || was.menu_service !== e.window.menu_service || was.menu_path !== e.window.menu_path)) {
                AppMenu.notifyMenuCoords()
            }
            // skip_taskbar and the class may be known only a moment after the window
            if (!isPolkit && (i < 0 || (was && (was.app !== e.window.app || was.skip_taskbar !== e.window.skip_taskbar)))) launchSeen(e.window, true)
        }
        else if (e.type === "remove") { reported = reported.filter(w => w.id !== e.id); setThumbnail(e.id, "") }
        else if (e.type === "color_picked") colorPicked(e.color || "")
        else if (e.type === "thumb") setThumbnail(e.id, e.path ? "file://" + e.path : "")
        else if (e.type === "active") { active = e.id; launchSeen(windows.find(w => w.id === e.id), false) }
        else if (e.type === "pointer") pointerOutput = e.output
        else if (e.type === "expected") expected = e.places
        else if (e.type === "surface") root.surface(e.serial, e.act, e.x, e.y, e.output)
        else if (e.type === "shortcut") root.shortcut(e.name, e.output || "")
    }

    KvartsSocket {
        id: sock
        name: "wm"
        onMessage: msg => root.handle(msg)
    }
}
