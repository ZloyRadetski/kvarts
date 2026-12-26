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
    readonly property real opacity: p
    readonly property real xScale: 0.5 + 0.5 * p
    readonly property real yScale: 0.5 + 0.5 * p
    readonly property real scale: 1
    // from the centre, whatever the edge: shift back by half of what the edge origin would move it
    readonly property real dx: -dirX * (w / 2) * (1 - xScale)
    readonly property real dy: -dirY * (h / 2) * (1 - yScale)
}
