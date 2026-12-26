pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Applications: launching them, and the ones pinned to the taskbar. Pinned apps are stored one
// desktop-file id per line in the profile's folder, ~/.config/kvarts/profiles/<name>/pinned-apps (edit it by hand if you like).
// Pin / unpin from the taskbar menu, or drop a .desktop file on the bar.
Singleton {
    id: root
    readonly property var defaults: ["firefox", "org.kde.dolphin", "Alacritty"]
    property var pinned: defaults
    // the proxy environment of the session (kvarts-netd). Read here, not only in run(), so Network connects when the shell starts
    // and has its first snapshot by the time something is launched
    readonly property var launchEnv: Network.launchEnv

    // The .desktop files are read in the background and again whenever one changes. heuristicLookup() is a plain
    // function, so a binding that asked too early kept "not found" (a blank icon) for good: look up through entry().
    property int scans: 0
    Connections { target: DesktopEntries; function onApplicationsChanged() { root.scans++ } }
    function entry(app) { scans; return app ? DesktopEntries.heuristicLookup(app) : null }

    // like entry(), for a name a program calls itself: "kcalc" is org.kde.kcalc, "Calculator" may be its title
    function find(name) {
        const n = norm(name)
        return entry(name) || (n ? DesktopEntries.applications.values.find(e => norm(e.id).split(".").pop() === n || norm(e.name) === n) : null) || null
    }
    // what a menu of applications offers, by name
    readonly property var visible: { scans; return DesktopEntries.applications.values.filter(e => !e.noDisplay).sort((a, b) => a.name.localeCompare(b.name)) }
    function norm(x) { return String(x || "").toLowerCase().replace(/\.desktop$/, "") }
    function has(app) { const n = norm(app); return pinned.some(p => norm(p) === n) }
    function pin(app) { if (app && !has(app)) save(pinned.concat([String(app).replace(/\.desktop$/, "")])) }
    function unpin(app) { const n = norm(app); save(pinned.filter(p => norm(p) !== n)) }
    function launch(app) {
        Shell.close("launcher")
        const e = entry(app)
        if (e) run(e)
        else if (!String(app).startsWith("-")) { Shell.announceLaunch(app); Quickshell.execDetached({ command: ["gtk-launch", app], environment: launchEnv }) }
    }
    // a file or folder, with the application that opens its type
    function openFile(path) { if (String(path).startsWith("-")) return; Quickshell.execDetached({ command: ["xdg-open", path], environment: launchEnv }) }
    // Start an entry (a DesktopEntry or one of its actions). The shell's own processes keep the environment they were
    // started with, so a proxy switched on later would not reach the program: give it the current one (`launchEnv`).
    // `app`: whose action it is; an entry itself is announced by its own id, an action without `app` is not
    function run(entry, app) {
        Shell.announceLaunch(app || (entry.startupClass !== undefined ? entry.id : ""))
        const env = Network.launchEnv
        if (!entry.command || entry.command.length === 0 || entry.runInTerminal || Object.keys(env).length === 0) { entry.execute(); return }
        Quickshell.execDetached({ command: entry.command, workingDirectory: entry.workingDirectory, environment: env })
    }
    function save(l) { pinned = l; file.setText(l.join("\n") + "\n") }

    // The order of the taskbar's icons (what you drag them into), one app key per line in
    // the profile's task-order file. Apps not listed follow in order of appearance.
    property var order: []
    function saveOrder(keys) { order = keys; orderFile.setText(keys.join("\n") + "\n") }
    FileView {
        id: orderFile
        onLoadFailed: root.order = []
        path: Config.ready ? Config.profileDir + "/task-order" : ""
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            const l = text().split("\n").map(s => s.trim()).filter(s => s.length > 0 && !s.startsWith("#"))
            if (JSON.stringify(l) !== JSON.stringify(root.order)) root.order = l
        }
    }

    FileView {
        id: file
        path: Config.ready ? Config.profileDir + "/pinned-apps" : ""
        onLoadFailed: root.pinned = root.defaults      // a profile that never pinned anything
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            const l = text().split("\n").map(s => s.trim()).filter(s => s.length > 0 && !s.startsWith("#"))
            if (JSON.stringify(l) !== JSON.stringify(root.pinned)) root.pinned = l
        }
    }
}
