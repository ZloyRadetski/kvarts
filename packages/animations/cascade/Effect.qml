import QtQuick
// Per-item staggered pop from the cursor with subtle scale overshoot.
// The `stagger: true` flag tells PopupMenu / ContextMenu to grow the card height
// along with the wave of appearing items (no text squishing).
QtObject {
    property real p: 1
    property bool entering: true
    property real dirX: 0
    property real dirY: 1
    property real w: 0
    property real h: 0
    readonly property bool stagger: true
    readonly property real stretch: 1.65
    readonly property real opacity: Math.min(1, p * 3.2)
    readonly property real scale: 1
    readonly property real dx: 0
    readonly property real dy: 0
}
