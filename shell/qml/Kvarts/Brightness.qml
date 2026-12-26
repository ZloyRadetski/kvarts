pragma Singleton
import Quickshell
import QtQuick

// Screen brightness. The whole API for packages:
//
//   Brightness.displays              [{id, name, percent}], empty when no screen can be set
//   Brightness.refresh()             ask the screens again (takes a moment on external monitors)
//   Brightness.set(id, percent)      1..100
//
// kvarts-wmd does the work: logind for a laptop panel, DDC/CI for a monitor.
Singleton {
    id: root
    property var displays: []
    signal adjusted()       // someone set a value (slider, keys), not a reading from the screens

    function refresh() { Windows.send({ cmd: "brightness" }) }
    // A drag or a fast wheel sets values many times a second, and a monitor takes long to write (DDC).
    // So the screen of the shell follows at once, the window service gets only the newest value every
    // 120 ms, and its answers are held back until things go quiet: old ones would pull the value back.
    property var _want: ({})        // id -> the value waiting to be sent
    property var _late: null        // the last list that came while the user was still turning
    function set(id, percent) {
        const p = Math.max(1, Math.min(100, Math.round(percent)))
        const d = displays.find(d => d.id === id)
        if (!d || d.percent === p) return
        displays = displays.map(x => x.id === id ? Object.assign({}, x, { percent: p }) : x)
        _want[id] = p
        if (!sendT.running) flush()
        sendT.restart()
        settleT.restart()
        adjusted()
    }
    function flush() {
        const w = _want
        _want = ({})
        for (const id in w) Windows.send({ cmd: "set_brightness", id, percent: w[id] })
    }
    function update(list) {
        if (settleT.running) { _late = list; return }
        displays = list
    }
    Timer { id: sendT; interval: 120; repeat: true
            onTriggered: { if (Object.keys(root._want).length) root.flush(); else stop() } }
    Timer { id: settleT; interval: 500
            onTriggered: { if (root._late) { root.displays = root._late; root._late = null } } }

    Component.onCompleted: if (Windows.known) refresh()
    Connections { target: Windows; function onKnownChanged() { if (Windows.known) root.refresh() } }
}
