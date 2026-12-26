pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Search for launchers, done by kvarts-searchd (search.sock): applications, files, Settings pages, system
// actions, sums and currencies. It forgives case, the keyboard layout and typos.
//     Search.query("10 usd", "all", 9)   filter: all | app | img | file | rec
//     Search.hits    [{kind, id, name, detail, icon}]   kind: app | file | image | folder | setting | action
//     Search.answer  null or {kind: calc | money | pending | error, title, detail, copy}
//     Search.open(hit)   opens apps, files and settings pages; actions are the launcher's to do
Singleton {
    id: root
    property var hits: []
    property var answer: null
    property int seq: 0
    property var last: null
    readonly property bool connected: sock.connected

    function send(cmd) { sock.send(cmd) }
    function query(text, filter, limit) {
        last = { cmd: "query", seq: ++seq, text: text, filter: filter, limit: limit }
        send(last)
    }
    function open(hit) {
        send({ cmd: "used", kind: hit.kind, id: hit.id })
        if (hit.kind === "app") {
            const e = DesktopEntries.byId(hit.id)
            if (e) Apps.run(e); else Apps.launch(hit.id)
        } else if (hit.kind === "setting") Shell.openSettings(hit.id)
        else if (hit.kind !== "action") Apps.openFile(hit.id)
    }

    KvartsSocket {
        id: sock
        name: "search"
        onConnectedChanged: if (connected && root.last) root.send(root.last)
        onMessage: e => { if (e.type === "results" && e.seq === root.seq) { root.answer = e.answer; root.hits = e.hits } }
    }
}
