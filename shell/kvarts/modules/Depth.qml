import Quickshell.Io
import QtQuick
import Kvarts 1.0

// The depth of one monitor's desktop: which neural net is downloaded, and the cut-out of the picture now shown.
// The work is done by `kvarts-cutout`; nothing of the net runs inside the shell.
Item {
    id: depth
    property var screen
    property string picture                 // path of the picture on screen, "" while it is changing
    property bool wanted: false             // something could stand behind the subject
    property bool peek: false               // show which part of the picture is the subject

    readonly property bool on: Config.get("desktop.depth", false, screen)
    readonly property string model: Config.get("desktop.depth_model", "light")

    property var models: ({})               // id → { installed, megabytes, enough_memory }
    readonly property bool installed: !!(models[model] && models[model].installed)
    property string fetching: ""            // the model being downloaded
    property real progress: 0
    property string error: ""               // a code of kvarts-cutout
    property bool none: false               // the net found no subject in this picture
    readonly property bool cutting: cutter.running

    // ---- the cut-out: one run at a time, and only the latest request counts
    readonly property string key: wanted && on && installed && picture ? model + "\n" + picture : ""
    property string cutFor: ""
    property string cutFile: ""
    readonly property url shown: key && key === cutFor && cutFile ? "file://" + cutFile : ""
    onKeyChanged: next()
    function next() {
        if (cutter.running || !key || key === cutFor) return
        cutFor = key; cutFile = ""; none = false; error = ""
        cutter.answer = null
        cutter.command = ["kvarts-cutout", "cut", picture, model]
        cutter.running = true
    }
    function parse(line) { try { return JSON.parse(line) } catch (e) { return null } }
    Process {
        id: cutter
        property var answer
        stdout: SplitParser { onRead: line => cutter.answer = depth.parse(line) }
        onExited: {
            if (depth.cutFor === depth.key) {
                const a = cutter.answer
                if (a && a.file) depth.cutFile = a.file
                else if (a && a.file === null) depth.none = true
                else depth.error = a && a.error || "runtime"     // no answer: it was killed
            } else depth.cutFor = ""
            depth.next()
        }
    }

    // ---- the models
    function refresh() { if (!status.running) status.running = true }
    function fetch(id) {
        if (fetcher.running) return
        error = ""; progress = 0; fetching = id
        fetcher.command = ["kvarts-cutout", "fetch", id]
        fetcher.stdinEnabled = true
        fetcher.running = true
    }
    // told on its input, so that it can stop its own download and take the half file away
    function cancel() {
        if (!fetcher.running) return
        fetcher.write("cancel\n")
        if (!installed) Config.set("desktop.depth", false, screen)
    }
    // the one button of a first use: the setting on, and the net it needs
    function turnOn() { Config.set("desktop.depth", true, screen); fetch(model) }
    function remove(id) { remover.command = ["kvarts-cutout", "remove", id]; remover.running = true }
    function take(line) {
        const a = parse(line)
        if (!a) return
        if (a.models) { models = a.models; cutFor = ""; next() }
        if (a.progress !== undefined) progress = a.progress
        if (a.error && a.error !== "canceled") error = a.error
    }
    Process {
        id: status
        command: ["kvarts-cutout", "status"]
        stdout: SplitParser { onRead: line => depth.take(line) }
    }
    Process {
        id: remover
        stdout: SplitParser { onRead: line => depth.take(line) }
    }
    Process {
        id: fetcher
        stdout: SplitParser { onRead: line => depth.take(line) }
        onExited: { depth.fetching = ""; depth.refresh() }
    }
    Component.onCompleted: refresh()
}
