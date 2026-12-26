pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The layout chosen by hand in a folder: "grid" | "list" | "columns". The file manager and the file dialog share it;
// they are different processes, so the file is read again before every change.
Singleton {
    id: root
    readonly property int most: 400
    property var map: read()

    function of(path) { return map[path] || "" }
    function remember(path, view) {
        file.reload()
        file.waitForJob()
        const next = read()
        delete next[path]                      // the newest are last, the oldest go first
        next[path] = view
        for (const old of Object.keys(next).slice(0, -most)) delete next[old]
        map = next
        file.setText(JSON.stringify(next))
    }
    function read() {
        try {
            const m = JSON.parse(file.text())
            return m && typeof m === "object" && !Array.isArray(m) ? m : {}
        } catch (e) { return {} }
    }

    FileView {
        id: file
        path: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/kvarts/file-views.json"
        blockLoading: true
        blockWrites: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: root.map = root.read()
    }
}
