pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Persistent JSON data store for a standalone extension (`~/.local/share/kvarts/ext-data/<id>/store.json`).
// Automatically scoped to the running extension (`Config.extId`); keeps large or mutable state
// (scratchpad notes, todo lists, timers) out of the profile's config.toml and isolated inside bwrap.
//
//   ExtStore.data                current JSON object ({})
//   ExtStore.ready               true once the initial read has completed
//   ExtStore.get(key, fallback)  read one key
//   ExtStore.set({ a: 1, ... })  shallow-merge keys and schedule a debounced save
//   ExtStore.put(key, value)     set one key
//   ExtStore.remove(key)         delete one key
//   ExtStore.clear()             reset to {}
//   ExtStore.flush()             write pending changes immediately
Singleton {
    id: root

    readonly property string extId: {
        const id = Config.extId
        return (id && id !== "." && id !== ".." && id.indexOf("/") < 0 && id.indexOf("\\") < 0) ? id : ""
    }
    readonly property string storeDir: {
        const base = (Quickshell.env("XDG_DATA_HOME") || (Quickshell.env("HOME") + "/.local/share")) + "/kvarts/ext-data"
        return extId !== "" ? (base + "/" + extId) : ""
    }
    readonly property string filePath: storeDir !== "" ? (storeDir + "/store.json") : ""

    property var data: ({})
    property bool ready: false
    property bool _dirReady: false
    property bool _pendingWrite: false
    signal reread()

    function parse(text) {
        if (!text) return ({})
        try {
            const v = JSON.parse(text)
            return (v && typeof v === "object" && !Array.isArray(v)) ? v : ({})
        } catch (e) {
            return ({})
        }
    }

    function read() {
        if (!filePath) { ready = true; return }
        data = parse(file.text())
        ready = true
    }

    function get(key, fallback) {
        const v = data[key]
        return v === undefined ? fallback : v
    }

    function set(patch) {
        if (!patch || typeof patch !== "object") return
        data = Object.assign({}, data, patch)
        if (filePath) later.restart()
    }

    function put(key, value) {
        if (!key) return
        const next = Object.assign({}, data)
        next[key] = value
        data = next
        if (filePath) later.restart()
    }

    function remove(key) {
        if (!key || data[key] === undefined) return
        const next = Object.assign({}, data)
        delete next[key]
        data = next
        if (filePath) later.restart()
    }

    function clear() {
        data = ({})
        if (filePath) later.restart()
    }

    function _writeNow() {
        if (!filePath) return
        file.setText(JSON.stringify(data, null, 2))
    }

    function flush() {
        later.stop()
        if (!filePath) return
        if (_dirReady) {
            _writeNow()
        } else {
            _pendingWrite = true
            mkdirProc.running = true
        }
    }

    Process {
        id: mkdirProc
        command: ["mkdir", "-p", root.storeDir]
        onExited: {
            root._dirReady = true
            if (root._pendingWrite) {
                root._pendingWrite = false
                root._writeNow()
            }
        }
    }

    FileView {
        id: file
        path: root.filePath
        blockLoading: true
        blockAllReads: true
        blockWrites: true
        printErrors: false
        watchChanges: root.filePath !== ""
        onFileChanged: {
            reload()
            if (!later.running && file.text() !== JSON.stringify(root.data, null, 2)) {
                root.read()
                root.reread()
            }
        }
    }

    Timer {
        id: later
        interval: 350
        onTriggered: root.flush()
    }

    Component.onCompleted: {
        read()
        if (storeDir !== "") mkdirProc.running = true
    }
    Component.onDestruction: if (later.running || _pendingWrite) _writeNow()
}
