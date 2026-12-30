import QtQuick
import QtQuick.Shapes
import Kvarts 1.0

// Ties a menu to the button it came from: the plate of the menu runs out towards the button and grows as narrow as it.
//     MenuNeck { pane: pane; edge: "bottom"; gap: 8; middle: 210; wide: 40 }
// `edge`: the side of `pane` the panel is on; `middle`: of the button, along that side; `gap`: how far away it is.
// A plate of glass has none: two panes of glass over each other would show a seam.
Shape {
    id: root
    required property Surface pane
    property string edge: "bottom"
    property int gap: 8
    property real middle: 0
    property real wide: 40
    readonly property bool upright: edge === "left" || edge === "right"
    readonly property real side: upright ? pane.height : pane.width
    readonly property real slant: gap
    readonly property real half: Math.min(wide, 96) / 2
    // it never eats into a corner of the plate
    readonly property real least: pane.radius + slant + half
    readonly property real at: Math.max(least, Math.min(side - least, middle))
    readonly property real over: Theme.border
    visible: !pane.glass && half > 4 && side > 2 * least && Math.abs(at - middle) < half
    anchors.fill: parent
    preferredRendererType: Shape.CurveRenderer
    // `u` along the side, `v` from the plate towards the panel
    function point(u, v) {
        return edge === "top" ? Qt.point(pane.x + u, pane.y - v) : edge === "left" ? Qt.point(pane.x - v, pane.y + u)
             : edge === "right" ? Qt.point(pane.x + pane.width + v, pane.y + u) : Qt.point(pane.x + u, pane.y + pane.height + v)
    }
    function flank(way) {
        const l = [point(at + way * (half + slant), -over / 2)]
        // in a round style the flank is a curve
        if (Theme.cutCorners) l.push(point(at + way * half, slant - over / 2))
        else for (let k = 1; k <= 8; k++) { const t = k / 8; l.push(point(at + way * (half + slant * (1 - t) * (1 - t)), slant * t * (2 - t) - over / 2)) }
        l.push(point(at + way * half, gap))
        return l
    }
    ShapePath {
        strokeColor: "transparent"; strokeWidth: -1; fillColor: root.pane.color
        PathPolyline { path: [root.point(root.at - root.half - root.slant, -root.over)].concat(root.flank(-1), root.flank(1).reverse(), [root.point(root.at + root.half + root.slant, -root.over)]) }
    }
    component Side: ShapePath {
        property int way: 1
        strokeColor: root.pane.border.color; strokeWidth: root.over; fillColor: "transparent"
        PathPolyline { path: root.flank(way) }
    }
    Side { way: -1 }
    Side { way: 1 }
}
