import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The selection frame on the empty desktop: press the left button and drag. There is nothing on the desktop
// to select yet; `area` is the selected rectangle, for the day there is.
MouseArea {
    id: sel
    property point from
    property point to
    readonly property rect area: Qt.rect(Math.min(from.x, to.x), Math.min(from.y, to.y), Math.abs(to.x - from.x), Math.abs(to.y - from.y))
    property bool selecting: false
    // the frame is drawn in this item (same size and place as the area), so it can lie over the widgets
    property Item frameHost: sel
    acceptedButtons: Qt.LeftButton
    // the pointer may leave this screen while the button is down; the frame stays on it
    function at(m) { return Qt.point(Math.max(0, Math.min(width, m.x)), Math.max(0, Math.min(height, m.y))) }
    onPressed: m => { Popups.dismiss(); fade.stop(); selecting = false; frame.opacity = 1; from = to = at(m) }
    onPositionChanged: m => {
        to = at(m)
        if (!selecting && Math.max(area.width, area.height) >= drag.threshold) selecting = true
    }
    onReleased: if (selecting) fade.restart()
    onCanceled: selecting = false

    Cut {
        id: frame
        parent: sel.frameHost
        visible: sel.selecting
        x: sel.area.x; y: sel.area.y; width: sel.area.width; height: sel.area.height
        size: Theme.rTile
        fill: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.18)
        line: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85)
        NumberAnimation { id: fade; target: frame; property: "opacity"; to: 0; duration: Anim.ms(140); onFinished: sel.selecting = false }
    }
}
