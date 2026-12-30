import QtQuick
import Kvarts 1.0

// One of a list, for lists too long for Segmented: its name and the chosen value in one row, which unfolds the others.
//     ChoiceRow { text: "Microphone"; options: [{ id: "", text: "Default" }, …]; current: Config.get("record.mic_device", "")
//                 onPicked: id => Config.set("record.mic_device", id) }
// A current value that is not in the list (an unplugged device) is shown as it is.
Column {
    id: root
    property string text: ""
    property var options: []
    property string current: ""
    property bool opened: false
    signal picked(string id)
    width: parent ? parent.width : 0
    onVisibleChanged: if (!visible) opened = false

    MenuRow {
        text: root.text
        sub: { const o = root.options.find(o => o.id === root.current); return o ? o.text : root.current }
        trail: root.opened ? "−" : "+"
        onClicked: root.opened = !root.opened
    }
    Repeater {
        model: root.opened ? root.options : []
        MenuRow {
            required property var modelData
            indent: 12
            text: modelData.text
            current: modelData.id === root.current
            // closing takes this row away, and with it its names: they are kept first
            onClicked: { const list = root, id = modelData.id; list.opened = false; list.picked(id) }
        }
    }
}
