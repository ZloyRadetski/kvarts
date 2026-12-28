import QtQuick
import Kvarts 1.0

// What is held and moved: the knob of a switch, the thumb of a slider. Dense at rest; where the style wants a lens
// (`lens`) it swells into a drop of clear glass while it is `held`, and `over` (the track) is seen through it.
//     Knob { width: 28; height: 18; radius: 9; color: look.knob_color; lens: Style.toggle.lens; held: area.pressed; over: track }
// Its own size stays: only the drawing swells, so nothing around it moves.
Item {
    id: root
    property color color: Theme.inkBright
    property real radius: 0
    property bool lens: false
    property bool held: false
    property Item over: null
    property real swell: 3               // px on each side
    property real melt: lens && held ? 1 : 0
    Behavior on melt { NumberAnimation { duration: Anim.ms(130); easing.type: Easing.OutQuad } }

    Loader {
        x: -root.swell * root.melt; y: x * 0.7
        width: root.width - 2 * x; height: root.height - 2 * y
        active: root.melt > 0
        sourceComponent: Lens { over: root.over; follow: Qt.point(root.x, root.y); radius: Math.min(height / 2, root.radius + root.swell); force: root.melt }
    }
    Rectangle {
        x: -root.swell * root.melt; y: x * 0.7
        width: root.width - 2 * x; height: root.height - 2 * y
        radius: root.radius > 0 ? root.radius - y : 0
        color: root.color
        opacity: 1 - root.melt
    }
}
