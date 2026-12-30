import QtQuick
import Kvarts 1.0

// A numbered tree with lines: the sections of the settings, the places of a file window.
//     Tree { items: [{ id: "look", text: "Look", items: [{ id: "theme", text: "Theme", note: "3" }] }]
//            current: page; onPicked: id => page = id }
// A branch opens on a click; `opened` holds the ids of the open ones and may be set from outside.
Column {
    id: root
    property var items: []                   // [{ id, text, note, items }]
    property string current: ""
    property var opened: []
    signal picked(string id)
    width: parent ? parent.width : 0

    readonly property var rows: {
        const out = []
        // `rails`: for every level above, whether its line goes on below this row
        const walk = (list, rails, number) => list.forEach((it, i) => {
            const last = i === list.length - 1, kids = it.items || []
            const n = number === "" ? String(i + 1).padStart(2, "0") : number + "." + (i + 1)
            out.push({ it, rails, last, kids: kids.length > 0, open: opened.includes(it.id), number: n })
            if (kids.length && opened.includes(it.id)) walk(kids, rails.concat([!last]), n)
        })
        walk(items || [], [], "")
        return out
    }
    function turn(id) { opened = opened.includes(id) ? opened.filter(x => x !== id) : opened.concat([id]) }

    Repeater {
        model: root.rows
        Cut {
            id: row
            required property var modelData
            readonly property int depth: modelData.rails.length
            readonly property bool here: modelData.it.id === root.current
            width: root.width; height: Theme.itemH
            size: Theme.radius * Style.row.radius
            fill: (ma.pressed ? Style.row.press : here ? Style.row.on : ma.containsMouse ? Style.row.hover : Style.row).fill
            activeFocusOnTab: true
            function act() { if (modelData.kids) root.turn(modelData.it.id); else root.picked(modelData.it.id) }
            Keys.onReturnPressed: act()
            Keys.onSpacePressed: act()
            // the line of the row's own level, and those of the levels above that go on
            Repeater {
                model: row.depth
                Item {
                    required property int index
                    readonly property bool own: index === row.depth - 1
                    x: 18 + index * 18; height: row.height
                    Rectangle { visible: parent.own || row.modelData.rails[parent.index + 1]; width: 1; color: Theme.plate
                                height: parent.own && row.modelData.last ? row.height / 2 : row.height }
                    Rectangle { visible: parent.own; y: row.height / 2; width: 10; height: 1; color: Theme.plate }
                }
            }
            Text {
                id: num
                x: row.depth ? 18 + row.depth * 18 : 10; anchors.verticalCenter: parent.verticalCenter
                text: row.modelData.number; color: row.here || ma.containsMouse ? Theme.dim : Theme.faint
                font.family: Theme.fontMono; font.pixelSize: Theme.fNote; font.weight: Font.Medium
            }
            Text {
                anchors { left: num.right; leftMargin: 10; right: end.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                elide: Text.ElideRight; text: row.modelData.it.text; textFormat: Text.PlainText
                color: (row.here ? Style.row.on : Style.row).text
                font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: row.here || !row.depth ? Font.Bold : Font.Medium
            }
            Text {
                id: end
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                text: row.modelData.kids ? (row.modelData.open ? "−" : "+") : row.modelData.it.note || ""
                color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
            }
            Glide { on: ma.containsMouse; radius: row.size }
            Corners { shown: row.activeFocus; gap: 1 }
            MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: row.act() }
        }
    }
}
