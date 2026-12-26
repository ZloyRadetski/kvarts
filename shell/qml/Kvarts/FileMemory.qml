pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// What the file windows remember between two starts and what is no setting: the open tabs, the columns of the list and
// their widths, the side panel, the searches kept. The look of a folder is in FileViews.
//     FileMemory.get("columns", {})      FileMemory.set("columns", {...})
// The manager and the file dialog are different processes, so the file is read again before every change.
Singleton {
    id: root
    property var map: read()

    function get(key, fallback) { const v = map[key]; return v === undefined || v === null ? fallback : v }
    function set(key, value) {
        file.reload()
        file.waitForJob()
        const next = read()
        if (value === undefined || value === null) delete next[key]
        else next[key] = value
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
        path: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/kvarts/file-window.json"
        blockLoading: true
        blockWrites: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: root.map = root.read()
    }
}
