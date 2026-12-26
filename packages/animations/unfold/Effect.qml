import QtQuick
// Modern smooth unfold from the cursor/edge (Win11 / Fluent style).
QtObject {
    property real p: 1
    property bool entering: true
    property real dirX: 0
    property real dirY: 1
    property real w: 0
    property real h: 0
    readonly property real opacity: Math.min(1, p * 1.45)
    readonly property real xScale: 0.96 + 0.04 * p
    readonly property real yScale: 0.86 + 0.14 * p
    readonly property real scale: 1
    readonly property real dx: (1 - p) * 4 * dirX
    readonly property real dy: (1 - p) * 8 * dirY
}
