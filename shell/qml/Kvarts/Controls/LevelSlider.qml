import QtQuick
import Kvarts 1.0

// A level 0..1 on a ruler: drag, click or turn the wheel; arrows when it has the focus. `moved(v)` asks for a new value,
// the owner sets `value` (so what is drawn is what the system says). While `dragging`, `moved` may be taken as a
// preview: released() or canceled() ends the drag. `name` is what it is called aloud.
// `face`: drawn instead of the ruler over the whole item, for a picture that is itself the slider (see GrainSlider);
// it takes the value from `shown`. `vertical`: from the bottom up, for a slider that is taller than wide.
Item {
    id: root
    property real value: 0
    property real step: 0.05           // of an arrow or the wheel
    property int steps: 0              // where values come only in steps: how many, for the ticks (see TickRuler)
    property bool dim: false
    property string name: ""
    property real thick: 0             // of a solid track, if not as thick as usual,
    property string icon: ""           // which then has this icon in it, at its beginning
    property Component face: null
    property bool vertical: false
    signal moved(real value)
    signal released()
    signal canceled()
    property bool dragging: false      // set before the first `moved` of a drag (MouseArea.pressedChanged comes after)
    implicitHeight: 20
    activeFocusOnTab: true
    function ask(v) { root.moved(Math.max(0, Math.min(1, v))) }
    Keys.onLeftPressed: ask(value - step)
    Keys.onRightPressed: ask(value + step)
    Keys.onUpPressed: e => { if (vertical) ask(value + step); else e.accepted = false }
    Keys.onDownPressed: e => { if (vertical) ask(value - step); else e.accepted = false }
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
    Loader { id: drawn; anchors.fill: parent; active: !!root.face; sourceComponent: root.face }
    // the face comes to life once more, if it can
    function playFace() { if (drawn.item && drawn.item.play) drawn.item.play() }
    readonly property bool faced: !!face || own.drawn
    PartCode {
        id: own
        code: root.face ? "" : Style.slider.code
        api: Component { QtObject {
            readonly property real value: root.shown
            readonly property real from: 0
            readonly property real to: 1
            readonly property real mark: ruler.markWidth     // the pointer reaches `value` at mark/2 + value * (width - mark)
            readonly property bool pressed: root.dragging
            readonly property bool hovered: area.containsMouse
            readonly property bool focused: root.activeFocus
            readonly property bool enabled: root.enabled
            readonly property bool dim: root.dim
        } }
    }
    TickRuler {
        id: ruler
        visible: !root.faced
        anchors.fill: parent
        readonly property var look: root.dim ? Style.slider.off : Style.slider
        track: look.line     // the way still to go shows how far it can be turned
        value: root.shown; steps: root.steps; lively: root.lively; held: root.dragging
        color: look.fill; markColor: look.thumb_color
        tick: root.thick > 0 && !Style.slider.ticks ? root.thick : Style.slider.track
    }
    // on the lit part; when that is too short for it, behind the mark
    Icon {
        id: sign
        visible: !root.faced && root.icon !== "" && root.thick > 0 && !Style.slider.ticks
        readonly property bool inside: ruler.reached > size + 1.5 * Theme.s3
        name: root.icon; size: Math.round(root.thick * 0.5); anchors.verticalCenter: parent.verticalCenter
        x: inside ? Theme.s3 * 0.75 : ruler.reached + Theme.s3
        color: !inside ? Theme.inkBright : Theme.on(ruler.color)
    }
    Corners { shown: root.activeFocus && !root.dragging }
    MouseArea {
        id: area
        anchors.fill: parent; preventStealing: true; hoverEnabled: true
        function at(m) {
            const mark = root.face ? 0 : ruler.markWidth
            root.ask(root.vertical ? 1 - m.y / height : (m.x - mark / 2) / (width - mark))
        }
        onPressed: m => { root.dragging = true; at(m) }
        onPositionChanged: m => { if (pressed) at(m) }
        onReleased: { root.dragging = false; root.released() }
        onCanceled: { root.dragging = false; root.canceled() }
        onWheel: w => root.ask(root.value + (w.angleDelta.y > 0 ? root.step : -root.step))
    }
}
