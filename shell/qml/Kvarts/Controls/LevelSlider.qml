import QtQuick
import Kvarts 1.0

// A level 0..1 on a ruler: drag, click or turn the wheel; arrows when it has the focus. `moved(v)` asks for a new value,
// the owner sets `value` (so what is drawn is what the system says). While `dragging`, `moved` may be taken as a
// preview: released() or canceled() ends the drag. `name` is what it is called aloud.
Item {
    id: root
    property real value: 0
    property real step: 0.05
    property bool dim: false
    property string name: ""
    signal moved(real value)
    signal released()
    signal canceled()
    property bool dragging: false      // set before the first `moved` of a drag (MouseArea.pressedChanged comes after)
    implicitHeight: 20
    activeFocusOnTab: true
    function ask(v) { root.moved(Math.max(0, Math.min(1, v))) }
    Keys.onLeftPressed: ask(value - step)
    Keys.onRightPressed: ask(value + step)
    Accessible.role: Accessible.Slider
    Accessible.name: name
    Accessible.description: Math.round(value * 100) + " %"
    Accessible.focusable: true
    Accessible.onIncreaseAction: ask(value + step)
    Accessible.onDecreaseAction: ask(value - step)

    // what is drawn glides to a value set from outside (a key, the wheel, another program); a drag is followed at once
    property real shown: Math.max(0, Math.min(1, value))
    Behavior on shown { enabled: !root.dragging; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    readonly property bool lively: area.containsMouse || root.dragging || root.activeFocus
    opacity: enabled ? 1 : 0.4
    TickRuler {
        id: ruler
        anchors.fill: parent
        track: root.dim ? Theme.plate : Theme.faint     // the ticks still to go show how far it can be turned
        value: root.shown; lively: root.lively
        color: root.dim ? Theme.faint : Theme.accent; markColor: root.dim ? Theme.dim : Theme.inkBright
    }
    Corners { shown: root.activeFocus && !root.dragging }
    MouseArea {
        id: area
        anchors.fill: parent; preventStealing: true; hoverEnabled: true
        function at(x) { root.ask((x - ruler.markWidth / 2) / (width - ruler.markWidth)) }
        onPressed: m => { root.dragging = true; at(m.x) }
        onPositionChanged: m => { if (pressed) at(m.x) }
        onReleased: { root.dragging = false; root.released() }
        onCanceled: { root.dragging = false; root.canceled() }
        onWheel: w => root.ask(root.value + (w.angleDelta.y > 0 ? root.step : -root.step))
    }
}
