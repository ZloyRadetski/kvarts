pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Icons by name, for what Qt's own lookup (Quickshell.iconPath) cannot find. Qt reads the icon themes once and never
// notices an icon installed afterwards, so an app installed while the shell runs had a blank icon until the shell was
// restarted. `kvarts-ctl icon` reads the disk afresh: names are collected, asked for in one batch, and the answers
// kept. Names with no answer are asked again when the list of applications changes (an install, an upgrade).
//   Icons.path(name)    file path or "" (the answer arrives later: bind to it)
Singleton {
    id: root
    property var found: ({})          // name -> path ("" = looked, nothing)
    property var queue: []
    property var running: []

    function path(name) { return found[name] !== undefined ? found[name] : (ask(name), "") }
    function ask(name) {
        if (!name || queue.indexOf(name) >= 0 || running.indexOf(name) >= 0) return
        // in place: a new list would re-run the binding that asked, from inside it (a binding loop)
        queue.push(name)
        batch.restart()
    }

    Timer { id: batch; interval: 40; onTriggered: if (!proc.running && root.queue.length) { root.running = root.queue; root.queue = []; proc.running = true } }
    Process {
        id: proc
        command: ["kvarts-ctl", "icon"].concat(root.running)
        stdout: StdioCollector {
            onStreamFinished: {
                const f = Object.assign({}, root.found)
                for (const n of root.running) f[n] = ""
                for (const l of text.split("\n")) { const i = l.indexOf("\t"); if (i > 0) f[l.slice(0, i)] = l.slice(i + 1) }
                root.found = f
            }
        }
        onRunningChanged: if (!running) { root.running = []; if (root.queue.length) batch.restart() }
    }

    // a new or changed .desktop file: what was not found may be there now
    Connections {
        target: DesktopEntries
        function onApplicationsChanged() {
            const f = Object.assign({}, root.found)
            for (const n in f) if (f[n] === "") delete f[n]
            root.found = f
        }
    }

    // icon theme changed in Settings: drop the whole cache so icons re-resolve in the new theme
    readonly property string iconTheme: Config.get("icons.theme", "")
    onIconThemeChanged: root.found = ({})
}
