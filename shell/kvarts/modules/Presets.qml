import Quickshell
import Quickshell.Io
import QtQuick
import Kvarts 1.0

// Saved looks of a desktop: where the widgets stand, the picture, depth and parallax. One list for all monitors and
// profiles. A preset is a copy of those settings; the settings of the widgets (their options.toml) are, but what they keep (notes, lists) is not.
Scope {
    id: root
    // every key a preset holds, with the value an unset one stands for
    readonly property var keys: ({
        "desktop.widgets": "[]", "desktop.depth": false, "desktop.parallax": false, "desktop.parallax_kind": "layers", "desktop.parallax_strength": "medium",
        "widget.options": "{}", "wallpaper.path": "", "wallpaper.slideshow": false, "wallpaper.folder": "", "wallpaper.interval": 10, "wallpaper.shuffle": true
    })
    property var list: []                    // [{ id, name, values }]
    readonly property string home: Quickshell.env("XDG_DATA_HOME") || Quickshell.env("HOME") + "/.local/share"
    FileView {
        id: file
        path: root.home + "/kvarts/presets.json"
        blockLoading: true; blockAllReads: true; blockWrites: true; printErrors: false
        watchChanges: true                   // the other monitor's editor writes it too
        onFileChanged: { reload(); root.read() }
    }
    function read() {
        try { const v = JSON.parse(file.text()); list = Array.isArray(v) ? v : [] } catch (e) { list = [] }
    }
    function write(next) { list = next; file.setText(JSON.stringify(next, null, 1)) }
    Component.onCompleted: { read(); readPast() }

    // `widget.options` is not a config key: it is { uid: options } of the widgets in `desktop.widgets`, read from and
    // written to the files the widgets keep
    function withStore(uid, fn) {
        const store = Qt.createComponent("WidgetStore.qml").createObject(root, { uid: uid })
        if (!store) return
        store.read()
        try { return fn(store) } finally { store.destroy() }
    }
    function uidsOf(json) {
        try { return JSON.parse(json).map(e => e && e.uid).filter(u => u) } catch (e) { return [] }
    }
    function optionsOf(screen) {
        const out = {}
        for (const uid of uidsOf(Config.get("desktop.widgets", "[]", screen))) {
            const o = withStore(uid, s => s.options)
            if (o) out[uid] = o          // {} too: applying puts the defaults back
        }
        return JSON.stringify(out)
    }
    // a widget the preset does not mention keeps its options; one it mentions gets exactly these
    function applyOptions(json) {
        let all = {}
        try { all = JSON.parse(json) || {} } catch (e) { return }
        for (const uid in all) withStore(uid, s => s.replaceOptions(all[uid]))
    }
    function current(screen) {
        const out = {}
        for (const k in keys) out[k] = k === "widget.options" ? optionsOf(screen) : Config.get(k, keys[k], screen)
        return out
    }
    // put a preset on one screen. `host`: the desktop of that screen in the widget editor, which can then undo
    function put(screen, values, host) {
        for (const k in values) {
            if (!(k in keys)) continue
            if (k === "widget.options") applyOptions(values[k])
            else if (k === "desktop.widgets" && host) host.replace(values[k])
            else Config.set(k, values[k], screen)
        }
    }
    // ---- the desktops that applying a preset replaced, the newest last: [[{ screen: name, values }]]. On disk, so
    // that one can be put back after the editor was closed, and after several presets one after another
    property var past: []
    FileView {
        id: kept
        path: root.home + "/kvarts/presets-before.json"
        blockLoading: true; blockAllReads: true; blockWrites: true; printErrors: false
        watchChanges: true
        onFileChanged: { reload(); root.readPast() }
    }
    function readPast() {
        try { const v = JSON.parse(kept.text()); past = Array.isArray(v) ? v : [] } catch (e) { past = [] }
    }
    function writePast(next) { past = next; kept.setText(JSON.stringify(next)) }
    // before `values` are put on `screens`; nothing is kept when they would change nothing
    function remember(screens, values) {
        const now = screens.map(s => ({ screen: s.name, values: current(s) }))
        const same = now.every(b => Object.keys(values).every(k => !(k in keys) || b.values[k] === values[k]))
        if (!same) writePast(past.concat([now]).slice(-10))
        return !same
    }
    // the last of them, taken off the list
    function takePast() {
        const last = past.length ? past[past.length - 1] : []
        writePast(past.slice(0, -1))
        return last
    }
    function add(name, screen) { write(list.concat([{ id: Date.now().toString(36), name: name, values: current(screen) }])) }
    function change(id, patch) { write(list.map(p => p.id === id ? Object.assign({}, p, patch) : p)) }
    function overwrite(id, screen) { change(id, { values: current(screen) }) }
    function remove(id) { write(list.filter(p => p.id !== id)) }
}
