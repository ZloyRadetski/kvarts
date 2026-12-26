import Quickshell
import QtQuick
import Kvarts 1.0

// The trusted host of the `file-manager` slot: registers with kvarts-filed (`files.sock`) and builds
// one FileManagerWindow per open window. 0 windows when idle -> minimal RAM, instant open on request.
Scope {
    id: root
    property string builtin
    Component.onCompleted: FileManagerHost.serve()

    Variants {
        model: FileManagerHost.windows
        FileManagerWindow {
            required property var modelData
            builtin: root.builtin
            winSpec: modelData
        }
    }
}
