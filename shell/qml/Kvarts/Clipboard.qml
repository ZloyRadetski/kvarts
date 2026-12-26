pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The clipboard history, kept by kvarts-clipd (clip.sock). Needs the package permission "clipboard".
//     Clipboard.items         [{id, text, time, pinned}], newest first
//     Clipboard.copy(item)    put it on the clipboard again (it moves to the top)
//     Clipboard.remove(item)  forget it
//     Clipboard.pin(item, on) a pinned item stays after Clear and after a restart
//     Clipboard.clear()       forget everything except pinned items
//     Clipboard.undo()        bring back what the last remove or clear forgot, for up to 30 seconds
Singleton {
    id: root
    property var items: []
    readonly property bool connected: sock.connected

    function send(cmd) { sock.send(cmd) }
    function copy(item) { send({ cmd: "copy", id: item.id }) }
    function remove(item) { send({ cmd: "delete", id: item.id }) }
    function pin(item, on) { send({ cmd: "pin", id: item.id, pinned: on }) }
    function clear() { send({ cmd: "clear" }) }
    function undo() { send({ cmd: "undo" }) }

    KvartsSocket {
        id: sock
        name: "clip"
        onMessage: e => { if (e.type === "items") root.items = e.items }
    }
}
