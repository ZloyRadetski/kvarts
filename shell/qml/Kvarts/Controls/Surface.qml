import QtQuick
import Kvarts 1.0

// The base of everything visible: a paper slab with a hairline and cut corners. It answers to the names of a
// Rectangle (color, radius, border.color, border.width), which packages set on it, and has no others of its own:
// a control built on it may call its properties as it likes.
Item {
    id: surface
    component Edge: QtObject {
        property color color: Theme.line
        property real width: Theme.border
    }
    property color color: Theme.paper
    property real radius: Theme.radius
    readonly property Edge border: Edge {}

    Cut {
        anchors.fill: parent
        fill: surface.color; size: surface.radius
        line: surface.border.color; lineWidth: surface.border.width
    }
}
