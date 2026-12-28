import QtQuick
import Kvarts 1.0

// A panel part: add "note" to the panel's layout (Settings → Taskbar → Layout) and write the text in
// this part's options. The panel gives the part a `bar` property (slot = bar thickness, vertical).
// Options are read with Config.get("panel-parts.note.<key>", fallback); see packages/panel-parts/README.md.
Item {
    id: part
    property var bar
    readonly property bool vertical: bar ? bar.vertical : false
    readonly property int slot: bar ? bar.slot : 48
    readonly property string text: String(Config.get("panel-parts.note.text", "Kvarts"))

    visible: text !== ""
    implicitWidth: text === "" ? 0 : (vertical ? slot : label.implicitWidth + 24)
    implicitHeight: text === "" ? 0 : (vertical ? label.implicitWidth + 16 : slot)

    Text {
        id: label
        anchors.centerIn: parent
        rotation: part.vertical ? 90 : 0
        text: part.text
        color: Glass.ink(part.bar, part.text === "" ? Theme.dim : Theme.inkBright)
        font.family: Theme.fontUi
        font.pixelSize: Config.get("panel-parts.note.size", 13)
    }
}
