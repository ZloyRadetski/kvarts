import QtQuick
import Kvarts 1.0

// A picture made of grain: a small rhombus (in a round style a disc) in every cell of a grid, larger where the picture
// is brighter. It may show a level: every cell says from which level on it is lit.
//     Grain { width: 200; height: 80; grain: 8; level: Audio.volume
//             cell: (x, y, w, h) => y > h * (1 - x / w) ? [4, 1.5, x / w] : null }
// `cell` is asked once for every cell (x, y: its middle) and answers null for an empty one or
// [size when lit, size when not, the level 0..1 it lights up at], the sizes from the middle to the tip in pixels.
// `of`: what the answers depend on; the picture is made anew when it changes. A new level, colour or `grow` costs
// nothing: a shader does the rest. When it appears the grain grows out of nothing (`arrives`); play() shows it again.
Item {
    id: root
    property int grain: 8                      // of a cell, in pixels
    property var cell: null
    property var of: null
    property real level: 1
    property color color: Theme.inkBright
    property color endColor: color             // the lit colour runs to this one from left to right
    property color offColor: Theme.plate
    property bool arrives: true
    property real grow: 1
    readonly property int cols: Math.max(0, Math.floor(width / grain))
    readonly property int rows: Math.max(0, Math.floor(height / grain))
    readonly property real fromX: Math.floor((width - cols * grain) / 2)
    readonly property real fromY: height - rows * grain
    readonly property bool software: GraphicsInfo.api === GraphicsInfo.Software

    function play() { if (Anim.on && !Anim.less) coming.restart(); else grow = 1 }
    Component.onCompleted: if (arrives) play()
    NumberAnimation { id: coming; target: root; property: "grow"; from: 0; to: 1; duration: Anim.ms(850); easing.type: Easing.OutCubic }

    // [column, row, lit size, other size, level] of the cells that are not empty
    function each(put) {
        if (!cell) return
        for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
            const v = cell(fromX + (i + 0.5) * grain, fromY + (j + 0.5) * grain, width, height)
            if (v) put(i, j, v[0], v[1], v[2] || 0)
        }
    }
    onOfChanged: again()
    onCellChanged: again()
    onColsChanged: again()
    onRowsChanged: again()
    function again() { cells4.requestPaint(); plain.requestPaint() }

    // four pixels a cell: the middle of a block is its colour at any scale of the screen
    Canvas {
        id: cells4
        width: Math.max(1, root.software ? 1 : root.cols * 4); height: Math.max(1, root.software ? 1 : root.rows * 4)
        opacity: 0
        smooth: false
        onPaint: {
            const c = getContext("2d"), byte = v => Math.max(0, Math.min(255, Math.round(v * 255)))
            c.fillStyle = "#000000"      // data: an empty cell
            c.fillRect(0, 0, width, height)
            if (root.software) return
            root.each((i, j, on, off, at) => {
                c.fillStyle = "rgb(" + byte(on / root.grain) + "," + byte(at) + "," + byte(off / root.grain) + ")"      // data: the numbers of a cell
                c.fillRect(i * 4, j * 4, 4, 4)
            })
        }
    }
    ShaderEffect {
        visible: !root.software && root.cols > 0 && root.rows > 0
        anchors.fill: parent
        property var map: cells4
        property real cellSize: root.grain
        property size box: Qt.size(width, height)
        property point from: Qt.point(root.fromX, root.fromY)
        property size cells: Qt.size(root.cols, root.rows)
        property real level: Math.max(0, Math.min(1, root.level))
        property real grow: root.grow
        property real bow: Theme.cutCorners ? 0 : 1
        property color color: root.color
        property color endColor: root.endColor
        property color offColor: root.offColor
        fragmentShader: "grain.frag.qsb"
    }
    // the CPU renderer has no shaders: the same, painted
    Canvas {
        id: plain
        visible: root.software
        width: root.software ? root.width : 1; height: root.software ? root.height : 1
        readonly property var watched: [root.level, root.grow, root.color, root.endColor, root.offColor]
        onWatchedChanged: if (root.software) requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.clearRect(0, 0, width, height)
            if (!root.software) return
            root.each((i, j, on, off, at) => {
                const lit = root.level >= at && root.level > 0, x = root.fromX + (i + 0.5) * root.grain, y = root.fromY + (j + 0.5) * root.grain
                const r = (lit ? on : off) * Math.max(0, Math.min(1, root.grow * 1.6 - 0.6 * at)), t = x / root.width
                if (r < 0.2) return
                const a = root.color, b = root.endColor
                c.fillStyle = lit ? Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a) : root.offColor
                c.beginPath()
                if (Theme.cutCorners) { c.moveTo(x - r, y); c.lineTo(x, y - r); c.lineTo(x + r, y); c.lineTo(x, y + r); c.closePath() }
                else c.arc(x, y, r * 0.84, 0, 2 * Math.PI)
                c.fill()
            })
        }
    }
}
