import QtQuick
import Kvarts 1.0

// The titles of the columns of a table. A title sorts by its column, its edge makes the column wider, a right click asks
// for the menu of columns. One column has no width: it takes what is left. The owner keeps the widths:
//     TableHead { columns: [{ id: "name", title: "Name" }, { id: "size", title: "Size", width: 90, min: 60, max: 240, far: true }]
//                 sort: field; descending: down
//                 onSorted: id => …; onResized: (id, width) => …; onSettled: save(); onMenuRequested: (x, y) => … }
// `far`: written at the right edge of its column. Keys: Left and Right between the titles, Enter sorts, Ctrl+Left and
// Ctrl+Right change the width, Menu opens the menu. The cells of the rows take their places from `at(id)`: { x, width }.
FocusScope {
    id: root
    property var columns: []
    property string sort: ""
    property bool descending: false
    property real gap: 10                // between two columns
    signal sorted(string id)
    signal resized(string id, real width)
    signal settled()
    signal menuRequested(real x, real y)
    implicitHeight: 32
    activeFocusOnTab: true
    property int here: 0

    readonly property var places: {
        const out = {}
        let used = Math.max(0, columns.length - 1) * gap
        for (const c of columns) used += c.width || 0
        let x = 0
        for (const c of columns) {
            const w = c.width || Math.max(0, width - used)
            out[c.id] = { x: x, width: w }
            x += w + gap
        }
        return out
    }
    readonly property int loose: columns.findIndex(c => !c.width)
    function at(id) { return places[id] || { x: 0, width: 0 } }
    function widen(c, by) {
        if (!c || !c.width) return
        resized(c.id, Math.max(c.min || 40, Math.min(c.max || 600, c.width + by)))
        settled()
    }

    Keys.onPressed: e => {
        const c = columns[here]
        const ctrl = (e.modifiers & Qt.ControlModifier) !== 0
        if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) {
            const d = e.key === Qt.Key_Left ? -1 : 1
            if (ctrl) widen(c, d * 8)
            else here = Math.max(0, Math.min(columns.length - 1, here + d))
        } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { if (c) sorted(c.id) }
        else if (e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier))) { if (c) menuRequested(at(c.id).x, height) }
        else return
        e.accepted = true
    }

    MouseArea { anchors.fill: parent; acceptedButtons: Qt.RightButton; onClicked: m => root.menuRequested(m.x, m.y) }
    Repeater {
        // by place, not by value: a title stays the same object while its column is made wider
        model: root.columns.length
        Item {
            id: t
            required property int index
            readonly property var c: root.columns[index] || ({ id: "", title: "" })
            readonly property bool on: root.sort === c.id
            readonly property bool after: index > root.loose && root.loose >= 0
            x: root.at(c.id).x; width: root.at(c.id).width; height: root.height
            Accessible.role: Accessible.ColumnHeader
            Accessible.name: c.title + (on ? ", " + (root.descending ? I18n.tr("Descending") : I18n.tr("Ascending")) : "")
            Accessible.onPressAction: root.sorted(c.id)
            Item {
                id: word
                x: t.c.far ? t.width - width : 0
                width: Math.min(t.width, name.implicitWidth + (t.on ? 16 : 0)); height: t.height
                Text {
                    id: name
                    width: Math.min(implicitWidth, t.width - (t.on ? 16 : 0)); height: parent.height; verticalAlignment: Text.AlignVCenter
                    text: t.c.title; elide: Text.ElideRight
                    color: t.on || ma.containsMouse ? Theme.inkBright : Theme.dim
                    font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: t.on ? Font.DemiBold : Font.Medium
                }
                Icon { visible: t.on; anchors { left: name.right; leftMargin: 4; verticalCenter: parent.verticalCenter } name: root.descending ? "pan-down" : "pan-up"; size: 12; color: Theme.inkBright }
                Corners { shown: root.activeFocus && root.here === t.index; gap: -2 }
            }
            MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: { root.here = t.index; root.sorted(t.c.id) } }
            Rectangle { visible: !!t.c.width; x: t.after ? -root.gap / 2 : t.width + root.gap / 2; y: 9; width: 1; height: parent.height - 18; color: Theme.line }
            DragHandle {
                visible: !!t.c.width
                x: (t.after ? -root.gap / 2 : t.width + root.gap / 2) - width / 2; height: parent.height
                line: true; invert: t.after
                value: t.c.width || 0; min: t.c.min || 40; max: t.c.max || 600
                onResized: v => root.resized(t.c.id, Math.round(v))
                onReleased: root.settled()
            }
        }
    }
}
