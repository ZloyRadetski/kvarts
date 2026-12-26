import Quickshell
import QtQuick

// What ColorPick, FontPick, FilePick and PickerHost share: requests to kvarts-shelld, each with a tag that its answers carry and its own
// handlers. It connects when first used; what is asked before that is sent once connected.
Item {
    id: root
    property string socketName: "shell"
    property string cancelCmd: ""
    property bool used: false
    property int serial: 0
    property var calls: ({})
    property var queued: []
    signal message(var e)
    signal up()
    signal down()

    function ask(cmd, handlers) {
        const tag = Quickshell.processId + ":" + cmd.cmd + ":" + (++serial)
        calls[tag] = handlers
        used = true
        cmd.tag = tag
        send(cmd)
        return tag
    }
    function cancel(tag) {
        const h = take(tag)
        if (!h) return
        send({ cmd: cancelCmd, tag: tag })
        if (h.canceled) h.canceled()
    }
    function peek(tag) { return calls[tag] }
    function take(tag) { const h = calls[tag]; delete calls[tag]; return h }
    function send(cmd) { if (sock.connected) sock.send(cmd); else queued.push(cmd) }
    function sendNow(cmd) { if (sock.connected) sock.send(cmd) }

    KvartsSocket {
        id: sock
        name: root.socketName
        wanted: root.used
        onConnectedChanged: {
            if (connected) {
                root.up()
                const q = root.queued; root.queued = []; for (const c of q) sock.send(c)
            } else {
                root.down()
                for (const tag of Object.keys(root.calls)) { const h = root.take(tag); if (h.canceled) h.canceled() }
            }
        }
        onMessage: e => root.message(e)
    }
}
