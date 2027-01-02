pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Effective configuration from kvarts-configd: schema defaults → global theme → active profile → monitor.
//   Config.get("panels.kvarts.thickness", 40)           the profile's value
//   Config.get("panels.kvarts.thickness", 40, screen)   the value on that monitor (a ShellScreen or a connector name):
//                                         its own for `scope = "monitor"` settings, else the profile's
//   Config.set(key, value[, screen])      write it (with a screen: for that monitor only)
//   Config.profile / Config.profiles / Config.useProfile(name[, copyFrom])
// While a setting is being edited in Settings, `get` already answers with the new value (`preview`, never saved).
Singleton {
    id: root
    property var values: ({})
    // what is being edited: { values: {key: value}, monitors: {id: {key: value | null}} }, null = nothing
    property var preview: null
    // what `get` answers from. Only the objects along a previewed key are copies, the rest stay the same objects,
    // so bindings on them see no change
    readonly property var shown: preview ? overlaid(values, preview) : values
    readonly property bool connected: sock.connected
    // the first snapshot is here (or configd did not answer in 3 s and the defaults have to do). What is built before
    // that shows the default look and then jumps to the user's, so PackageHost waits for it
    property bool ready: false
    Timer { interval: 3000; running: !root.ready; onTriggered: { console.warn("config: no answer from kvarts-configd, using the defaults"); root.ready = true } }
    readonly property string profile: values.profile || "default"
    // the folder of the active profile: what belongs to a profile but is no setting is kept there
    readonly property string profileDir: (Quickshell.env("KVARTS_CONFIG_DIR")
        || (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/kvarts") + "/profiles/" + profile
    readonly property var profiles: values.profiles || ["default"]
    // what the look switcher shows of each: { name, theme, wallpaper, picture, screens: { connector: path }, colors }
    readonly property var profileCards: values.profile_cards || []

    function dig(v, path) {
        for (const p of path.split(".")) {
            if (v === undefined || v === null) return undefined
            v = v[p]
        }
        return v
    }
    // `v` with the value at `path` replaced (null = removed); `v` itself is left alone
    function withValue(v, path, value) {
        const copy = Object.assign({}, v), p = path[0]
        if (path.length > 1) copy[p] = withValue(copy[p], path.slice(1), value)
        else if (value === null) delete copy[p]
        else copy[p] = value
        return copy
    }
    function overlaid(base, preview) {
        let out = base
        for (const k in preview.values) out = withValue(out, k.split("."), preview.values[k])
        const monitors = preview.monitors || {}
        for (const name in (out.screens || {})) {
            const own = monitors[out.screens[name].monitor]
            for (const k in own) out = withValue(out, ["screens", name, "values"].concat(k.split(".")), own[k])
        }
        return out
    }
    function screenName(screen) { return screen === undefined || screen === null ? "" : (typeof screen === "string" ? screen : (screen.name || "")) }
    readonly property string extId: {
        const s = Quickshell.env("KVARTS_SLOT") || ""
        return s.startsWith("ext:") ? s.slice(4) : ""
    }
    function get(path, fallback, screen) {
        const name = screenName(screen)
        if (name) {
            const own = dig(dig(root.shown, "screens"), name)
            const v = own ? dig(own.values, path) : undefined
            if (v !== undefined && v !== null) return v
        }
        const v = dig(root.shown, path)
        return v === undefined || v === null ? fallback : v
    }
    // shortcut for standalone extensions (`KVARTS_SLOT=ext:<id>`): reads `extensions.<id>.<key>`
    function pkg(key, fallback, screen) {
        return get(extId !== "" && key.indexOf(".") < 0 ? ("extensions." + extId + "." + key) : key, fallback, screen)
    }
    // id of the monitor a screen is (its settings file), "" when configd does not know it yet
    function monitorOf(screen) { const s = dig(dig(root.values, "screens"), screenName(screen)); return s ? s.monitor : "" }
    // UI strings: Russian by default, English when the system language is not Russian
    function send(cmd) { sock.send(cmd) }
    function set(key, value, screen) { const s = screenName(screen); send(s ? { cmd: "set", key, value, screen: s } : { cmd: "set", key, value }) }
    function setPkg(key, value, screen) { set(extId !== "" && key.indexOf(".") < 0 ? ("extensions." + extId + "." + key) : key, value, screen) }
    function reset(key, screen) { const s = screenName(screen); send(s ? { cmd: "reset", key, screen: s } : { cmd: "reset", key }) }
    function useProfile(name, copyFrom) { send(copyFrom ? { cmd: "profile", name, copy_from: copyFrom } : { cmd: "profile", name }) }

    KvartsSocket {
        id: sock
        name: "config"
        onMessage: e => {
            if (e.type === "snapshot") { root.values = e.values; root.preview = e.preview || null; root.ready = true }
            else if (e.type === "preview") root.preview = Object.keys(e.values).length || e.monitors ? e : null
        }
        // a configd that went away has no preview of ours any more
        onConnectedChanged: if (!connected) root.preview = null
    }
    // outside a session (the login screen) there is no daemon: an exported copy of the values stands in
    FileView {
        path: Quickshell.env("KVARTS_CONFIG_FILE") || ""
        printErrors: false
        onLoaded: { try { root.values = JSON.parse(text()); root.ready = true } catch (e) { console.warn("config:", e) } }
    }
}
