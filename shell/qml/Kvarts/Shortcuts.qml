pragma Singleton
import Quickshell
import QtQuick

// What the keys do right now, asked from kvarts-wmd. Needs the package permission "shortcuts.read": the user's own
// commands are in the list.
//     Shortcuts.refresh()     ask for the list; call it when it is about to be seen, nothing follows it by itself
//     Shortcuts.known         an answer has come
//     Shortcuts.groups        [{ title, items: [{ title, keys: ["Meta+Shift+S", "Meta+LMB"] }] }], in the user's language;
//                             an action without keys is not in it. Controls.KeyCaps draws one of `keys`
Singleton {
    id: root
    property var groups: []
    property bool known: false
    property bool waiting: false
    function refresh() { waiting = true; Windows.send({ cmd: "shortcuts" }) }
    function update(list) { waiting = false; known = true; groups = list }     // from Windows, which owns the socket
    // asked before the socket was there (the first use in a process), or kvarts-wmd went away with the question
    Connections {
        target: Windows
        function onEpochChanged() { if (root.waiting) root.refresh() }
    }
}
