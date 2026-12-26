import Quickshell
import QtQuick

// The package in a window. One that does not load is reported, so the next one is tried.
Loader {
    required property QtObject greeter
    anchors.fill: parent
    Component.onCompleted: setSource(Quickshell.env("KVARTS_GREETER_PACKAGE"), { greeter: greeter })
    // quitting while the shell is still loading is ignored
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
    onStatusChanged: {
        if (status === Loader.Error) { console.log("kvarts-greeter: broken"); quit.start() }
        if (status === Loader.Ready) console.log("kvarts-greeter: ready")
    }
}
