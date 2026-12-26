import Quickshell
import QtQuick
import Kvarts 1.0

// Puts the panel part `name` on a panel: the installed package of that name (configd's `parts.<name>`), else the one
// Kvarts ships; a package that does not load gives way to the shipped one, so its place is never left empty.
//     AppletHost { name: "volume"; slot: height; pos: "top" }
// The part gets this object as its `bar` when no `bar` is given.
Item {
    id: host
    property string name: ""
    property int slot: 40
    property bool vertical: false
    property string pos: "bottom"
    property var screen: null
    property var bar: null

    readonly property string home: "file://" + Quickshell.env("HOME")
    readonly property var candidates: name === "" ? [] : [Config.get("parts." + name, ""),
        home + "/.local/share/kvarts/builtin/panel-parts/" + name + "/Main.qml",
        home + "/.config/kvarts/parts/" + name + ".qml"].filter((u, i, all) => u !== "" && all.indexOf(u) === i)
    property int attempt: 0
    onCandidatesChanged: attempt = 0

    implicitWidth: part.item ? part.item.implicitWidth : 0
    implicitHeight: part.item ? part.item.implicitHeight : 0

    Loader {
        id: part
        anchors.centerIn: parent
        source: host.candidates[host.attempt] || ""
        onLoaded: if ("bar" in item) item.bar = host.bar || host
        onStatusChanged: if (status === Loader.Error && host.attempt + 1 < host.candidates.length) Qt.callLater(() => host.attempt++)
    }
}
