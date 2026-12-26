import QtQuick
import Kvarts 1.0

// A list the user adds to, takes from and reorders:
//
//   ListField {
//       value: store.data.zones || []        // strings, in the user's order
//       item: "zone"                         // text | file | app | zone
//       onEdited: list => store.set({ zones: list })
//   }
//
//   what    for files: file | image | folder
//   max     how many entries at most (0 = no limit)
//   title   the header of the windows that choose an entry
// The list is the owner's: an edit only asks, `value` brings the result back.
// A removed entry is offered back ("Undo") under the list for half a minute, until the next edit.
Column {
    id: root
    property var value: []
    property string item: "text"
    property string what: "file"
    property string title: ""
    property int max: 0
    signal edited(var list)

    readonly property var list: Array.isArray(value) ? value : []
    spacing: 4

    property var gone: null              // the entry just removed: { at, value, left: how many stayed }
    function put(i, v) { gone = null; const l = list.slice(); l[i] = v; edited(l) }
    function add(v) { if (v !== "") { gone = null; edited(list.concat([v])) } }
    function remove(i) {
        gone = { at: i, value: list[i], left: list.length - 1 }
        forget.restart()
        edited(list.filter((_, n) => n !== i))
    }
    function restore() {
        if (!gone) return
        const l = list.slice()
        l.splice(gone.at, 0, gone.value)
        gone = null
        edited(l)
    }
    Timer { id: forget; interval: 30000; onTriggered: root.gone = null }
    function move(i, by) {
        gone = null
        const l = list.slice()
        l.splice(i + by, 0, l.splice(i, 1)[0])
        edited(l)
    }

    Repeater {
        // by count: a changed entry keeps its row (and the focus in it)
        model: root.list.length
        delegate: Item {
            id: row
            required property int index
            readonly property string entry: String(root.list[index] ?? "")
            width: root.width; height: 28
            Loader {
                id: editor
                anchors { left: parent.left; right: tools.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                sourceComponent: root.item === "file" ? fileRow : root.item === "app" ? appRow : root.item === "zone" ? zoneRow : textRow
            }
            Component {
                id: textRow
                Field { text: row.entry; onAccepted: text === "" ? root.remove(row.index) : root.put(row.index, text) }
            }
            // the pickers' buttons are as wide as their text: a row around each keeps them on the left
            Component { id: fileRow; Row { FileButton { width: Math.min(implicitWidth, editor.width); value: row.entry; what: root.what; title: root.title; onPicked: v => root.put(row.index, v) } } }
            Component { id: appRow; Row { AppButton { maxWidth: editor.width; value: row.entry; title: root.title; onPicked: v => root.put(row.index, v) } } }
            Component { id: zoneRow; Row { ZoneButton { width: Math.min(implicitWidth, editor.width); value: row.entry; title: root.title; onPicked: v => root.put(row.index, v) } } }
            Row {
                id: tools
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: 2
                TextButton { text: "↑"; tip: I18n.tr("Move up"); Accessible.name: tip; enabled: row.index > 0; opacity: enabled ? 1 : 0.3; onClicked: root.move(row.index, -1) }
                TextButton { text: "↓"; tip: I18n.tr("Move down"); Accessible.name: tip; enabled: row.index < root.list.length - 1; opacity: enabled ? 1 : 0.3; onClicked: root.move(row.index, 1) }
                TextButton {
                    text: "×"; tip: I18n.tr("Remove"); Accessible.name: tip
                    onClicked: {
                        const keys = activeFocus, list = root
                        list.remove(row.index)
                        // the row is gone: the keyboard goes to the way back
                        if (keys) Qt.callLater(() => { if (back.visible) undo.forceActiveFocus(Qt.TabFocusReason) })
                    }
                }
            }
        }
    }
    Item {
        id: back
        // only while the list is still what the removal left
        visible: !!root.gone && root.list.length === root.gone.left
        width: root.width; height: 28
        Text {
            anchors { left: parent.left; right: undo.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            elide: Text.ElideMiddle; textFormat: Text.PlainText; color: Theme.dim
            text: root.gone ? I18n.tr("Removed: %1").arg(root.gone.value) : ""
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        TextButton { id: undo; anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: I18n.tr("Undo"); onClicked: root.restore() }
    }
    // the next entry: typed (Enter adds it) or chosen
    Loader {
        width: root.width
        active: root.max <= 0 || root.list.length < root.max
        visible: active
        sourceComponent: root.item === "file" ? addFile : root.item === "app" ? addApp : root.item === "zone" ? addZone : addText
    }
    Component {
        id: addText
        Field { placeholder: I18n.tr("Add…"); onAccepted: { const v = text.trim(); text = ""; root.add(v) } }
    }
    Component { id: addFile; Row { FileButton { placeholder: I18n.tr("Add…"); what: root.what; title: root.title; onPicked: v => root.add(v) } } }
    Component { id: addApp; Row { AppButton { placeholder: I18n.tr("Add…"); title: root.title; onPicked: v => root.add(v) } } }
    Component { id: addZone; Row { ZoneButton { placeholder: I18n.tr("Add…"); title: root.title; onPicked: v => root.add(v) } } }
}
