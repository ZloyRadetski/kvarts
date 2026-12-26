import QtQuick
// Animation effect (see packages/animations/README.md). The host sets p (0 hidden … 1 shown), entering,
// dirX/dirY (unit vector towards the side it comes from) and w/h (size); it reads the values below.
QtObject {
    property real p: 1
    property bool entering: true
    property real dirX: 0
    property real dirY: 1
    property real w: 0
    property real h: 0
    readonly property real opacity: Math.min(1, p * 2)
    readonly property real scale: 1
    readonly property real xScale: dirX !== 0 ? p : 1
    readonly property real yScale: dirX !== 0 ? 1 : p
    readonly property real dx: 0
    readonly property real dy: 0
}
