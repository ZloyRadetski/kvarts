import QtQuick
import Kvarts 1.0

// Many small squares, one per day, hour or anything counted. The squares are as large as the box allows.
//     CellGrid { count: 365; levels: [1, 1, 0.5, …]; mark: 41 }
// When `interactive`, Tab reaches the grid, the arrows move brackets over the squares (`cursor`), Enter or Space clicks
// one. `name` is what the grid is called aloud, `cellName(index)` (a function, optional) says a square.
Canvas {
    id: root
    property int count: 0
    property int columns: 0                  // 0 = whatever makes the squares largest
    property var levels: []                  // 0..1 for each square; missing = 0
    property int mark: -1                    // the red one
    property real gap: 3
    property bool interactive: false
    property string name: ""
    property var cellName: null
    property int cursor: -1                  // the square the keyboard is on
    signal clicked(int index)
    property color color: Theme.accent
    property color track: Theme.line
    property color markColor: Theme.red

    readonly property int cols: {
        if (columns > 0) return columns
        let best = 1, size = 0
        for (let n = 1; n <= count; n++) {
            const s = Math.min((width + gap) / n, (height + gap) / Math.ceil(count / n))
            if (s > size) { size = s; best = n }
        }
        return best
    }
    readonly property int rows: Math.max(1, Math.ceil(count / cols))
    readonly property int cell: Math.max(1, Math.floor(Math.min((width + gap) / cols, (height + gap) / rows) - gap))
    readonly property real usedWidth: cols * (cell + gap) - gap
    readonly property real usedHeight: rows * (cell + gap) - gap

    onColsChanged: requestPaint()
    onCellChanged: requestPaint()
    onCountChanged: requestPaint()
    onLevelsChanged: requestPaint()
    onMarkChanged: requestPaint()
    onColorChanged: requestPaint()
    onTrackChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    onPaint: {
        const c = getContext("2d")
        c.reset()
        for (let i = 0; i < count; i++) {
            const x = (i % cols) * (cell + gap), y = Math.floor(i / cols) * (cell + gap)
            const v = Math.max(0, Math.min(1, levels[i] || 0))
            c.globalAlpha = 1
            c.fillStyle = track
            if (v < 1 && i !== mark) c.fillRect(x, y, cell, cell)
            if (v <= 0 && i !== mark) continue
            c.globalAlpha = i === mark ? 1 : v
            c.fillStyle = i === mark ? markColor : color
            c.fillRect(x, y, cell, cell)
        }
    }
    function go(by) { cursor = Math.max(0, Math.min(count - 1, cursor + by)) }
    HitArea {
        id: area
        anchors.fill: parent
        enabled: root.interactive; visible: enabled
        ring: false; pointing: true
        name: root.name
        description: root.cursor < 0 ? "" : root.cellName ? root.cellName(root.cursor) : I18n.tr("%1 of %2").arg(root.cursor + 1).arg(root.count)
        onActiveFocusChanged: if (activeFocus && (root.cursor < 0 || root.cursor >= root.count)) root.cursor = root.mark >= 0 ? root.mark : 0
        Keys.onLeftPressed: root.go(-1)
        Keys.onRightPressed: root.go(1)
        Keys.onUpPressed: if (root.cursor >= root.cols) root.go(-root.cols)
        Keys.onDownPressed: if (root.cursor + root.cols < root.count) root.go(root.cols)
        Keys.onPressed: e => {
            if (e.key === Qt.Key_Home) root.cursor = 0
            else if (e.key === Qt.Key_End) root.cursor = root.count - 1
            else return
            e.accepted = true
        }
        onClicked: m => {
            if (!m) { if (root.cursor >= 0 && root.cursor < root.count) root.clicked(root.cursor); return }
            const x = Math.floor(m.x / (root.cell + root.gap)), y = Math.floor(m.y / (root.cell + root.gap))
            const i = y * root.cols + x
            if (x >= 0 && x < root.cols && i >= 0 && i < root.count) { root.cursor = i; root.clicked(i) }
        }
    }
    Item {
        visible: area.activeFocus
        x: (root.cursor % root.cols) * (root.cell + root.gap); y: Math.floor(root.cursor / root.cols) * (root.cell + root.gap)
        width: root.cell; height: root.cell
        Corners { gap: 2; arm: 5 }
    }
}
