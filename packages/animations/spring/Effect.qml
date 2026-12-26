import QtQuick
// Crisp elastic pop from the cursor/edge with a subtle overshoot on enter.
QtObject {
    property real p: 1
    property bool entering: true
    property real dirX: 0
    property real dirY: 1
    property real w: 0
    property real h: 0
    readonly property real opacity: Math.min(1, p * 2.0)
    readonly property real scale: 0.85 + 0.15 * p + (entering ? Math.sin(p * Math.PI) * 0.035 : 0)
    readonly property real dx: (1 - p) * 6 * dirX
    readonly property real dy: (1 - p) * 6 * dirY
}
