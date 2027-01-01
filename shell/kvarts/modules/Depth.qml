import Quickshell.Io
import QtQuick
import Kvarts 1.0

// The depth of one monitor's desktop: which neural nets are downloaded, the cut-out of the picture now shown, and its
// depth map for the parallax with volume. The work is done by `kvarts-cutout`; nothing of a net runs inside the shell.
Item {
    id: depth
    property var screen
    property string picture                 // path of the picture on screen, "" while it is changing
    property bool wanted: false             // something could stand behind the subject
    property bool peek: false               // show which part of the picture is the subject

    property bool moving: false             // the parallax with volume is asked for

    readonly property bool on: Config.get("desktop.depth", false, screen)
    readonly property string model: Config.get("desktop.depth_model", "light")
    readonly property string mapModel: Config.get("desktop.parallax_model", "depth-small")

    property var models: ({})               // id → { installed, megabytes, enough_memory }
    readonly property bool installed: !!(models[model] && models[model].installed)
    readonly property bool mapInstalled: !!(models[mapModel] && models[mapModel].installed)
    property string fetching: ""            // the model being downloaded
    property real progress: 0
    property string fetchError: ""          // a code of kvarts-cutout, of the last download
    property string failed: ""              // the model that download was for

    // ---- one run of kvarts-cutout over the picture at a time, and only the latest request counts
    component Run: Process {
        id: run
        property string verb
        property string key                 // "model\npicture", "" while nothing is asked for
        property string madeFor: ""
        property string file: ""
        property string error: ""
        property bool none: false           // the net found nothing in this picture
        property var answer
        readonly property url shown: key && key === madeFor && file ? "file://" + file : ""
        onKeyChanged: next()
        function next() {
            if (running || !key || key === madeFor) return
            madeFor = key; file = ""; none = false; error = ""; answer = null
            const cut = key.indexOf("\n")
            command = ["kvarts-cutout", verb, key.slice(cut + 1), key.slice(0, cut)]
            running = true
        }
        // after a download or a failure: asked anew, but what is already shown stays
        function again() { if (!file) { madeFor = ""; next() } }
        stdout: SplitParser { onRead: line => { try { run.answer = JSON.parse(line) } catch (e) {} } }
        onExited: {
            if (madeFor === key) {
                const a = answer
                if (a && a.file) file = a.file
                else if (a && a.file === null) none = true
                else error = a && a.error || "runtime"     // no answer: it was killed
            } else madeFor = ""
            next()
        }
    }

    // ---- the cut-out
    Run { id: cutter; verb: "cut"; key: depth.wanted && depth.on && depth.installed && depth.picture ? depth.model + "\n" + depth.picture : "" }
    readonly property url shown: cutter.shown
    readonly property bool cutting: cutter.running
    readonly property bool none: cutter.none
    readonly property string error: failed === model && fetchError || cutter.error

    // ---- the depth map: white is near; `map` is ready to be drawn with once `mapped`
    Run { id: mapper; verb: "depth"; key: depth.moving && depth.mapInstalled && depth.picture ? depth.mapModel + "\n" + depth.picture : "" }
    readonly property alias map: mapImage
    readonly property bool mapped: mapper.shown.toString() !== "" && mapImage.status === Image.Ready
    readonly property bool mapping: mapper.running
    readonly property bool flat: mapper.none
    readonly property string mapError: failed === mapModel && fetchError || mapper.error
    Image { id: mapImage; visible: false; asynchronous: true; cache: false; source: mapper.shown }

    // ---- the models
    function refresh() { if (!status.running) status.running = true }
    function fetch(id) {
        if (fetcher.running) return
        fetchError = ""; failed = ""; progress = 0; fetching = id
        fetcher.command = ["kvarts-cutout", "fetch", id]
        fetcher.stdinEnabled = true
        fetcher.running = true
    }
    // told on its input, so that it can stop its own download and take the half file away
    function cancel() {
        if (!fetcher.running) return
        fetcher.write("cancel\n")
        if (fetching === model && !installed) Config.set("desktop.depth", false, screen)
    }
    // the one button of a first use: the setting on, and the net it needs
    function turnOn() { Config.set("desktop.depth", true, screen); fetch(model) }
    function remove(id) { remover.command = ["kvarts-cutout", "remove", id]; remover.running = true }
    function take(line) {
        let a
        try { a = JSON.parse(line) } catch (e) { return }
        if (a.models) { models = a.models; cutter.again(); mapper.again() }
        if (a.progress !== undefined) progress = a.progress
        if (a.error && a.error !== "canceled") { failed = fetching; fetchError = a.error }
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
    onOnChanged: if (on && Object.keys(models).length === 0) refresh()
    onMovingChanged: if (moving && Object.keys(models).length === 0) refresh()
    Component.onCompleted: if (on || moving) refresh()
}
