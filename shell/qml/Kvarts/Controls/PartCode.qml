import QtQuick
import Kvarts 1.0

// The QML of a rice that draws one part (`code` of its style). The control keeps the pointer, the keys and what screen
// readers hear; the loaded item only draws. It is as large as the part and has `required property var part`, an object
// made of `api` (docs/RICE-GUIDE.md lists what each part gives). While `drawn` the control leaves its own drawing out;
// code that does not load, or may not run here, leaves the standard one.
Loader {
    id: root
    property string code: ""
    property Component api
    readonly property bool drawn: status === Loader.Ready
    readonly property string url: code !== "" && OwnCode.allowed && OwnCode.trusted("file://" + code) ? "file://" + encodeURI(code) : ""
    property QtObject part: null
    anchors.fill: parent
    enabled: false          // no input of its own
    onUrlChanged: {
        source = ""
        if (part) part.destroy()
        part = url ? api.createObject(root) : null
        if (url) setSource(url, { part: part })
    }
    onStatusChanged: if (status === Loader.Error) console.warn("Kvarts: " + code + " does not load, the standard part is shown")
}
