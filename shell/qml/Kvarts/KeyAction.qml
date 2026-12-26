import QtQuick
import Quickshell
import Kvarts 1.0

// A keyboard action of a package. The package declares it in its settings.toml (`kind = "shortcut"`,
// `shortcut = "kvarts/<kind>.<id>.<name>"`); the user chooses the keys in Settings; the package hears only
// the name, never the keys:
//
//   KeyAction { name: "panels.kvarts.next"; onTriggered: output => next() }
//
//   KeyAction.name       the action's name without "kvarts/" (the shell's own ones: "task1", "launcher", ...)
//   KeyAction.enabled    false = ignore the action
//   KeyAction.screen     optional: a package that has one instance per screen sets its own screen here, and
//                        only the instance on the screen the key was pressed on reacts (the first screen
//                        when the pressed-on screen is unknown)
//   KeyAction.triggered  (output) the action fired; output = name of the screen it fired on ("" = unknown)
QtObject {
    id: root
    property string name: ""
    property bool enabled: true
    property var screen: null
    signal triggered(string output)

    function mine(output) {
        if (!screen) return true
        if (screen.name === output) return true
        // unknown or foreign output: the first screen answers
        return !Quickshell.screens.some(s => s.name === output) && screen === Quickshell.screens[0]
    }

    property Connections link: Connections {
        target: Windows
        function onShortcut(name, output) {
            if (root.enabled && root.name !== "" && name === root.name && root.mine(output)) root.triggered(output)
        }
    }
}
