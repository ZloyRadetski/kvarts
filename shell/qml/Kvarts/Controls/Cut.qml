import QtQuick
import QtQuick.Shapes
import Kvarts 1.0

// The shape of the style: a box with its corners cut at 45 degrees, a fill and a line whose slope is as thick
// as its sides. With theme.shape.cut = 0 it is a plain round rectangle, or with theme.shape.continuous = 1 one whose
// corners curve in gently (`cornered` in cut.frag); the CPU renderer draws those as arcs.
//
// On the GPU a small shader draws it: one quad, no geometry to rebuild when the size or a colour moves, and the
// sides land on whole pixels at any scale. The CPU renderer has no shaders, there it is a painted path.
//
// `hole: true` turns it inside out: the fill covers what lies outside the shape, so a picture under it gets cut
// corners in the colour of what is behind it (a clip is always a rectangle):
//     Image { id: pic }  Cut { anchors.fill: pic; hole: true; fill: Theme.paper; line: Theme.line }
// `lineFrom`..`lineTo` draw only a part of the line, clockwise from the middle of the top side: how much time is left,
// how much is done:
//     Cut { anchors.fill: card; fill: "transparent"; line: Theme.inkBright; lineFrom: 0; lineTo: job.done }
// Nothing is built while there is nothing to see, so an unlit highlight costs nothing.
Item {
    id: cut
    enum Corner { TopLeft = 1, TopRight = 2, BottomLeft = 4, BottomRight = 8, All = 15 }

    property color fill: Theme.paper
    property color line: "transparent"
    property real lineWidth: Theme.border
    property real size: Theme.radius
    property int corners: Cut.All
    property real others: 0             // the size of the corners that are not in `corners` (a bar gliding to the screen edge loses them)
    property bool hole: false
    property real lineFrom: 0
    property real lineTo: 1
    // the size as drawn: a cut never takes more than a third of the shorter side, a round corner ends as a half circle
    readonly property real most: Math.min(width, height) / (Theme.cutCorners ? 3 : 2)
    readonly property real drawn: Math.max(0, Math.min(size, most))

    readonly property bool lined: lineWidth > 0 && line.a > 0
    readonly property bool part: lined && (lineFrom > 0 || lineTo < 1)
    readonly property bool software: GraphicsInfo.api === GraphicsInfo.Software
    readonly property real othersDrawn: Math.max(0, Math.min(others, most))
    function cornerAt(corner) { return corners & corner ? drawn : othersDrawn }

    Loader {
        anchors.fill: parent
        active: (cut.fill.a > 0 || cut.lined && cut.lineTo > cut.lineFrom) && cut.width > 0 && cut.height > 0
        // a Rectangle knows only arcs
        readonly property bool arcs: !Theme.cutCorners && (!Theme.continuousCorners || cut.software)
        sourceComponent: !cut.hole && (!cut.part || cut.software) && (arcs || (cut.size <= 0 || !cut.corners) && cut.others <= 0) ? round
            : GraphicsInfo.api === GraphicsInfo.Unknown ? null : !cut.software ? shader : cut.hole ? frame : path
    }

    // the CPU renderer paints a part of the line by itself, over the fill
    Loader {
        anchors.fill: parent
        active: cut.part && cut.software && cut.lineTo > cut.lineFrom && cut.width > 0 && cut.height > 0
        sourceComponent: piece
    }

    Component {
        id: round
        Rectangle {
            readonly property real r: Math.max(0, Math.min(cut.size, Math.min(cut.width, cut.height) / 2))
            readonly property real o: Math.max(0, Math.min(cut.others, Math.min(cut.width, cut.height) / 2))
            antialiasing: cut.antialiasing || r > 0 || o > 0     // `antialiasing: true` for a straight box that is turned
            color: cut.fill
            border.color: cut.line
            border.width: cut.lined && !cut.part ? cut.lineWidth : 0
            topLeftRadius: cut.corners & Cut.TopLeft ? r : o
            topRightRadius: cut.corners & Cut.TopRight ? r : o
            bottomLeftRadius: cut.corners & Cut.BottomLeft ? r : o
            bottomRightRadius: cut.corners & Cut.BottomRight ? r : o
        }
    }
    Component {
        id: shader
        // one unit larger on every side: the sides may move out to a whole pixel
        Item {
            ShaderEffect {
                anchors { fill: parent; margins: -1 }
                readonly property size box: Qt.size(cut.width, cut.height)
                readonly property vector4d cuts: Qt.vector4d(cut.cornerAt(Cut.TopLeft), cut.cornerAt(Cut.TopRight),
                                                             cut.cornerAt(Cut.BottomLeft), cut.cornerAt(Cut.BottomRight))
                readonly property color fill: cut.fill
                readonly property color line: cut.line
                readonly property real lineWidth: cut.lined ? cut.lineWidth : 0
                readonly property real hole: cut.hole ? 1 : 0
                readonly property real bow: Theme.cutCorners ? 0 : 1
                readonly property real ramp: Theme.continuousCorners ? 1 : 0
                readonly property real lineFrom: cut.lineFrom
                readonly property real lineTo: cut.lineTo
                fragmentShader: "cut.frag.qsb"
            }
        }
    }
    Component {
        id: path
        Shape {
            id: shape
            readonly property real i: cut.lined ? cut.lineWidth / 2 : 0     // the line lies inside the box
            // the middle of the slope sits a little closer to the corner than the outline does
            function s(corner) { return cut.cornerAt(corner) + i }
            readonly property real tl: s(Cut.TopLeft)
            readonly property real tr: s(Cut.TopRight)
            readonly property real bl: s(Cut.BottomLeft)
            readonly property real br: s(Cut.BottomRight)
            readonly property real r: width - i
            readonly property real b: height - i
            ShapePath {
                fillColor: cut.fill
                strokeColor: cut.lined && !cut.part ? cut.line : "transparent"
                strokeWidth: cut.lined && !cut.part ? cut.lineWidth : -1
                joinStyle: ShapePath.MiterJoin
                PathPolyline {
                    path: [Qt.point(shape.tl, shape.i), Qt.point(shape.width - shape.tr, shape.i),
                           Qt.point(shape.r, shape.tr), Qt.point(shape.r, shape.height - shape.br),
                           Qt.point(shape.width - shape.br, shape.b), Qt.point(shape.bl, shape.b),
                           Qt.point(shape.i, shape.height - shape.bl), Qt.point(shape.i, shape.tl),
                           Qt.point(shape.tl, shape.i)]
                }
            }
        }
    }
    Component {
        id: piece
        Shape {
            id: some
            // the outline as points, from the middle of the top side round to it again
            function outline() {
                const i = cut.lineWidth / 2, w = width - i, h = height - i, l = [Qt.point(width / 2, i)]
                // a corner: where it begins, the tip of the box, where it ends
                const turn = (c, x0, y0, x1, y1, x2, y2) => {
                    const steps = Theme.cutCorners || !cut.cornerAt(c) ? 1 : 6
                    for (let k = 0; k <= steps; k++) {
                        const t = Math.PI / 2 * k / steps, u = 1 - Math.sin(t), v = 1 - Math.cos(t)
                        l.push(Qt.point(x1 + (x0 - x1) * u + (x2 - x1) * v, y1 + (y0 - y1) * u + (y2 - y1) * v))
                    }
                }
                const z = c => Math.max(i, cut.cornerAt(c) + (Theme.cutCorners ? i : 0))
                const a = z(Cut.TopLeft), b = z(Cut.TopRight), c = z(Cut.BottomRight), d = z(Cut.BottomLeft)
                turn(Cut.TopRight, width - b, i, w, i, w, b)
                turn(Cut.BottomRight, w, height - c, w, h, width - c, h)
                turn(Cut.BottomLeft, d, h, i, h, i, height - d)
                turn(Cut.TopLeft, i, a, i, i, a, i)
                l.push(l[0])
                return l
            }
            readonly property var points: outline()
            function piece(from, to) {
                const l = points, far = [0]
                for (let k = 1; k < l.length; k++) far.push(far[k - 1] + Math.hypot(l[k].x - l[k - 1].x, l[k].y - l[k - 1].y))
                const all = far[far.length - 1], s = from * all, e = to * all, out = []
                const at = (k, d) => {
                    const t = (d - far[k - 1]) / Math.max(1e-6, far[k] - far[k - 1])
                    return Qt.point(l[k - 1].x + (l[k].x - l[k - 1].x) * t, l[k - 1].y + (l[k].y - l[k - 1].y) * t)
                }
                for (let k = 1; k < l.length; k++) {
                    if (far[k] <= s || far[k - 1] >= e) continue
                    if (!out.length) out.push(at(k, Math.max(s, far[k - 1])))
                    out.push(far[k] <= e ? l[k] : at(k, e))
                }
                return out
            }
            ShapePath {
                fillColor: "transparent"; strokeColor: cut.line; strokeWidth: cut.lineWidth
                capStyle: ShapePath.FlatCap; joinStyle: ShapePath.MiterJoin
                PathPolyline { path: some.piece(Math.max(0, cut.lineFrom), Math.min(1, cut.lineTo)) }
            }
        }
    }
    Component {
        id: frame
        Shape {
            id: hole
            // the outline, clockwise from the end of the top left corner, `i` inside the box
            function outline(i) {
                const w = width - i, h = height - i, z = c => cut.cornerAt(c) > 0 ? cut.cornerAt(c) + (Theme.cutCorners ? i : 0) : i
                const to = (c, x, y) => Theme.cutCorners || !cut.cornerAt(c) ? `L${x} ${y}` : `A${z(c) - i} ${z(c) - i} 0 0 1 ${x} ${y}`
                const a = z(Cut.TopLeft), b = z(Cut.TopRight), c = z(Cut.BottomRight), d = z(Cut.BottomLeft)
                return `M${a} ${i}H${width - b}${to(Cut.TopRight, w, b)}V${height - c}${to(Cut.BottomRight, width - c, h)}`
                     + `H${d}${to(Cut.BottomLeft, i, height - d)}V${a}${to(Cut.TopLeft, a, i)}Z`
            }
            // four corner masks alone, so the CPU renderer does not scanline-fill the whole picture area
            function corners() {
                const w = width, h = height
                const a = cut.cornerAt(Cut.TopLeft), b = cut.cornerAt(Cut.TopRight), c = cut.cornerAt(Cut.BottomRight), d = cut.cornerAt(Cut.BottomLeft)
                const cutMode = Theme.cutCorners
                let p = ""
                if (a > 0) p += cutMode ? `M0 0H${a}L0 ${a}Z` : `M0 0H${a}A${a} ${a} 0 0 0 0 ${a}Z`
                if (b > 0) p += cutMode ? `M${w} 0V${b}L${w - b} 0Z` : `M${w} 0V${b}A${b} ${b} 0 0 0 ${w - b} 0Z`
                if (c > 0) p += cutMode ? `M${w} ${h}H${w - c}L${w} ${h - c}Z` : `M${w} ${h}H${w - c}A${c} ${c} 0 0 0 ${w} ${h - c}Z`
                if (d > 0) p += cutMode ? `M0 ${h}V${h - d}L${d} ${h}Z` : `M0 ${h}V${h - d}A${d} ${d} 0 0 0 ${d} ${h}Z`
                return p
            }
            ShapePath {
                fillColor: cut.fill; strokeWidth: -1
                PathSvg { path: hole.corners() }
            }
            ShapePath {
                fillColor: "transparent"; strokeColor: cut.lined && !cut.part ? cut.line : "transparent"; strokeWidth: cut.lined && !cut.part ? cut.lineWidth : -1
                PathSvg { path: cut.lined && !cut.part ? hole.outline(cut.lineWidth / 2) : "" }
            }
        }
    }
}
