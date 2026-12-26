import Quickshell
import QtQuick
import Kvarts 1.0

// The trusted host of the `file-picker` slot: registers with kvarts-filed (`files.sock`) and builds
// a FileWindow only while a request is active. No request -> no window, minimal RAM.
Scope {
    id: root
    property string builtin
    readonly property var request: FilePickerHost.request
    Component.onCompleted: FilePickerHost.serve()

    Variants {
        model: root.request ? [root.request] : []
        FileWindow {
            required property var modelData
            builtin: root.builtin
            request: modelData
        }
    }
}
