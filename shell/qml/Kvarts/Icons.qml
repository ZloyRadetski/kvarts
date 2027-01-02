pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Icons by name, for what Qt's own lookup (Quickshell.iconPath) cannot find. Qt reads the icon themes once and never
// notices an icon installed afterwards, so an app installed while the shell runs had a blank icon until the shell was
// restarted. `kvarts-ctl icon` reads the disk afresh: names are collected, asked for in one batch, and the answers
// kept. Names with no answer are asked again when the list of applications changes (an install, an upgrade); all of them
// when kvarts-wmd says that icons changed on disk (Windows.qml calls refresh()). The old answers stay until the new come.
//   Icons.path(name)    file path or "" (the answer arrives later: bind to it)
//   Icons.app(id)       the same for an application, from its entry as it is on disk now: Quickshell's DesktopEntries
//                       does not notice an entry edited in place
//   Icons.url(path)     file URL for an Image. Another one when the picture in the file is replaced: Qt keeps what it
//                       has once read under a URL
//   Icons.refresh()     look at the disk again
Singleton {
    id: root
    property var found: ({})          // name -> path ("" = looked, nothing)
    property var stamps: ({})         // path -> what kvarts-ctl said of the file; changed in place, nothing binds to it
    property var revisions: ({})      // path -> how many times the picture was replaced since we first saw it
    property var queue: []
    property var running: []

    function path(name) { return found[name] !== undefined ? found[name] : (ask(name), "") }
    function app(id) { return id ? path("app:" + id) : "" }
    function url(path) {
        if (!path) return ""
        // runtime window icons from kvarts-wmd carry a monotonic revision in their filename and live in tmpfs
        if (path.indexOf("/kvarts/win-icons/") < 0 && found[path] === undefined) ask(path)
        const r = revisions[path]
        return FilePick.url(path) + (r ? "?r=" + r : "")
    }
    // May an Image load this address on another thread (`asynchronous: Icons.apart(source)`)? Files, yes. An icon that Qt
    // finds itself (`Quickshell.iconPath`), never: KDE's icon library is not made for two threads, and looking a name
    // up while another icon is being drawn crashed the launcher.
    function apart(url) { return !String(url).startsWith("image://icon/") }
    function refresh() { for (const n in found) ask(n) }
    function ask(name) {
        if (!name || queue.indexOf(name) >= 0 || running.indexOf(name) >= 0) return
        // in place: a new list would re-run the binding that asked, from inside it (a binding loop)
        queue.push(name)
        batch.restart()
    }

    Timer { id: batch; interval: 40; onTriggered: if (!proc.running && root.queue.length) { root.running = root.queue; root.queue = []; proc.running = true } }
    Process {
        id: proc
        command: ["kvarts-ctl", "icon", "--stamp"].concat(root.running)
        stdout: StdioCollector {
            onStreamFinished: {
                const f = Object.assign({}, root.found), r = Object.assign({}, root.revisions)
                let replaced = false
                for (const n of root.running) f[n] = ""
                for (const l of text.split("\n")) {
                    const [name, path, stamp] = l.split("\t")
                    if (!path) continue
                    f[name] = path
                    if (!stamp || root.stamps[path] === stamp) continue
                    // the same path under two names comes twice, with one stamp
                    if (root.stamps[path]) { r[path] = (r[path] || 0) + 1; replaced = true }
                    root.stamps[path] = stamp
                }
                if (replaced) root.revisions = r
                // an answer that changes nothing must not run every binding on it again
                if (JSON.stringify(f) !== JSON.stringify(root.found)) root.found = f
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
