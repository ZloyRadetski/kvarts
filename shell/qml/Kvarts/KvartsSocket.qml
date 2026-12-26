import QtQuick
import Quickshell
import Quickshell.Io

// A client of a kvarts daemon's unix socket, <runtime dir>/<name>.sock. Every line is JSON and arrives as `message`.
// Connects while `wanted`; retries every 100 ms for the first 50 attempts, then every 2 s.
Item {
    id: root

    property string name
    property bool wanted: true
    readonly property bool connected: socket.connected
    signal message(var msg)

    onWantedChanged: socket.connected = wanted

    function send(obj) { if (socket.connected) { socket.write(JSON.stringify(obj) + "\n"); socket.flush() } }

    // the daemon may start listening a moment after the shell starts: ask often at first, then every 2 s
    property int retries: 0
    Timer {
        interval: root.retries < 50 ? 100 : 2000
        repeat: true
        running: root.wanted && !socket.connected
        onTriggered: { root.retries++; socket.connected = true }
    }

    Socket {
        id: socket
        path: (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/" + root.name + ".sock"
        connected: root.wanted
        parser: SplitParser {
            onRead: line => {
                try { root.message(JSON.parse(line)) }
                catch (e) { console.warn(root.name + ":", e) }
            }
        }
    }
}
