import Quickshell
import Quickshell.Io
import QtQuick
import Kvarts 1.0

// What one widget on the desktop keeps (a note's text, a list of things to do): a file per widget, written shortly
// after a change. It stays when the widget is removed, so that undo brings the widget back with its content.
// Its settings (options.toml) are a second file, in the folder of the profile: each profile has its own.
Scope {
    id: root
    property string uid
    property var data: ({})
    property var options: ({})
    signal reread()                  // another monitor's copy of the widget changed the data
    // the profile folder the options are from. Not bound to Config: a change waiting to be written goes to the old
    // profile's file first, and only then the path moves
    property string home: ""
    FileView {
        id: file
        path: (Quickshell.env("XDG_DATA_HOME") || Quickshell.env("HOME") + "/.local/share") + "/kvarts/widget-data/" + root.uid + ".json"
        blockLoading: true; blockAllReads: true; blockWrites: true; printErrors: false
        watchChanges: true
        onFileChanged: { reload(); if (!later.running && file.text() !== JSON.stringify(root.data)) { root.read(); root.reread() } }
    }
    FileView {
        id: own
        path: root.home ? root.home + "/widgets/" + root.uid + ".json" : ""
        blockLoading: true; blockAllReads: true; blockWrites: true; printErrors: false
        watchChanges: true      // a preset applied from the editor of another monitor writes the options
        onFileChanged: { reload(); if (!soon.running && (own.text() || seed.text()) !== JSON.stringify(root.options)) root.readOptions() }
    }
    // a widget of a new desktop ("seed-…") has its settings in the standard look, until they are first changed
    FileView {
        id: seed
        path: root.uid.startsWith("seed-") ? (Quickshell.env("XDG_DATA_HOME") || Quickshell.env("HOME") + "/.local/share") + "/kvarts/builtin/rices/kvarts/widgets/" + root.uid + ".json" : ""
        blockLoading: true; blockAllReads: true; printErrors: false
    }
    Timer { id: later; interval: 400; onTriggered: root.flush() }
    Timer { id: soon; interval: 400; onTriggered: root.flushOptions() }
    function parse(text) { try { return JSON.parse(text) || ({}) } catch (e) { return ({}) } }
    function read() { data = parse(file.text()) }
    function readOptions() { options = home ? parse(own.text() || seed.text()) : ({}) }
    function rebind() {
        const next = Config.ready ? Config.profileDir : ""
        if (next === home) return
        if (soon.running) flushOptions()
        home = next
        readOptions()
    }
    Connections {
        target: Config
        function onProfileDirChanged() { root.rebind() }
        function onReadyChanged() { root.rebind() }
    }
    function putOptions(all) { options = all; soon.restart() }
    function replaceOptions(all) { options = all; flushOptions() }
    function set(patch) { data = Object.assign({}, data, patch); later.restart() }
    function flush() { later.stop(); file.setText(JSON.stringify(data)) }
    function flushOptions() { soon.stop(); if (home) own.setText(JSON.stringify(options)) }
    // the options must be there even for a widget that keeps nothing itself: else its saved settings are not seen
    // after a restart, and the first change writes the file with that one change only
    Component.onCompleted: { read(); rebind() }
    Component.onDestruction: { if (later.running) flush(); if (soon.running) flushOptions() }
}
