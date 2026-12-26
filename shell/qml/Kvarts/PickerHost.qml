pragma Singleton
import Quickshell
import QtQuick

// The window's side of ColorPick and FontPick, for the desktop's shell only (modules/Pickers.qml): after serve()
// `request` is what to show (null: nothing). kvarts-shelld lets the desktop's process be the host and nobody else.
Singleton {
    id: root
    property bool serving: false
    property var request: null
    function serve() { if (serving) return; serving = true; calls.used = true; calls.sendNow({ cmd: "pick_host" }) }
    function answer(id, value, state) { calls.sendNow({ cmd: "pick_answer", id: id, value: value, state: state }) }

    PickCalls {
        id: calls
        onUp: if (root.serving) send({ cmd: "pick_host" })
        // the daemon is gone, and with it what was asked
        onDown: root.request = null
        onMessage: e => { if (e.type === "picker" && root.serving) root.request = e.request || null }
    }
}
