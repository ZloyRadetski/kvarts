pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Keyboard layouts as reported by kvarts-wmd. The events arrive on wm.sock, which Windows.qml owns:
// it hands them to update(); commands go back through Windows.send().
//   Keyboard.capsLock   whether Caps Lock is on, as of the last look(). It is read from the keyboard's light, so a window
//                       with a password calls look() when it opens and after each key
Singleton {
    id: root
    property var layouts: []          // [{short, variant, name}]
    property int current: 0
    // a process that shows only the layout (the password window) still needs the owner of wm.sock: this creates it
    readonly property var source: Windows
    readonly property string code: (layouts[current] ? layouts[current].short : "").toUpperCase()

    property bool capsLock: false
    function look() { settle.restart() }     // a moment later: the light follows the key

    function update(cur, list) { layouts = list || []; current = cur || 0 }
    function next() { Windows.send({ cmd: "next_layout" }) }
    function set(i) { Windows.send({ cmd: "set_layout", index: i }) }

    Timer { id: settle; interval: 80; onTriggered: leds.running = true }
    Process {
        id: leds
        command: ["sh", "-c", "cat /sys/class/leds/*::capslock/brightness"]
        stdout: StdioCollector { onStreamFinished: root.capsLock = /[1-9]/.test(text) }
    }
}
