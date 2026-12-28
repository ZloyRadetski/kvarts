import QtQuick
import Kvarts 1.0

// A switch: a square knob in a cut plate, white when it is on. It is clicked, or the knob is taken and pulled across.
// `toggled(on)` asks; the owner sets `checked`, so what is drawn is what the system says.
// `name` and `description` are what a screen reader hears; SwitchRow gives them. `framed`: off, it gets a frame that can be
// seen against what is under it (SwitchRow asks for it).
Item {
    id: root
    property bool checked: false
    property string name: ""
    property string description: ""
    property bool framed: false
    signal toggled(bool on)
    // what was pulled to stays for a moment: the system may answer a little later
    property bool asked: false
    property bool asking: false
    readonly property bool on: asking ? asked : checked
    onCheckedChanged: asking = false
    Timer { interval: 700; running: root.asking; onTriggered: root.asking = false }
    // the hand's way from where the knob stood, and the side it would be let go on
    property real pull: 0
    readonly property real travel: width - height
    readonly property bool shown: ma.dragging ? pull > (on ? -travel : travel) / 2 : on
    Behavior on pull { enabled: !ma.dragging; NumberAnimation { id: home; duration: Style.toggle.lens ? Anim.change : Anim.ms(120); easing.type: Style.toggle.lens ? Easing.InOutQuad : Easing.Linear } }
    readonly property var look: shown ? Style.toggle.on : Style.toggle
    implicitWidth: Style.toggle.width; implicitHeight: Style.toggle.height
    activeFocusOnTab: true
    Keys.onSpacePressed: root.toggled(!checked)
    Keys.onReturnPressed: root.toggled(!checked)
    Keys.onEnterPressed: root.toggled(!checked)
    Accessible.role: Accessible.CheckBox
    Accessible.name: name
    Accessible.description: description
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.focusable: true
    Accessible.onToggleAction: root.toggled(!checked)
    Accessible.onPressAction: root.toggled(!checked)
    opacity: enabled ? 1 : 0.4
    Corners { shown: root.activeFocus }
    PartCode {
        id: own
        code: Style.toggle.code
        api: Component { QtObject {
            readonly property bool checked: root.shown
            // where the knob is, 0 (off) to 1 (on): between them while it is pulled
            readonly property real position: Math.max(0, Math.min(1, (knob.x - knob.y) / Math.max(1, root.width - knob.width - 2 * knob.y)))
            readonly property bool pressed: ma.pressed
            readonly property bool focused: root.activeFocus
            readonly property bool enabled: root.enabled
        } }
    }
    Cut {
        id: track
        visible: !own.drawn
        anchors.fill: parent; size: Theme.radius * Style.toggle.radius
        fill: root.look.fill
        // the plate alone is too faint against what lies under it
        line: root.framed && !root.shown ? Theme.faint : root.look.line
        Behavior on fill { ColorAnimation { duration: Anim.ms(140) } }
    }
    Knob {
        id: knob
        property real place: root.on ? parent.width - width - y : y
        visible: !own.drawn
        height: root.look.knob; width: Math.max(height, root.look.knob_width)
        y: (parent.height - height) / 2; x: Math.max(y, Math.min(parent.width - width - y, place + root.pull))
        radius: Math.min(width / 2, height / 2, Theme.radius * Style.toggle.knob_radius)
        color: root.look.knob_color
        // glass until it has arrived, also after a short click
        lens: Style.toggle.lens; held: ma.pressed || slide.running || home.running; over: track
        Behavior on color { ColorAnimation { duration: Anim.ms(140) } }
        Behavior on place { NumberAnimation { id: slide; duration: Style.toggle.lens ? Anim.change : Anim.ms(120); easing.type: Style.toggle.lens ? Easing.InOutQuad : Easing.Linear } }
        Behavior on height { NumberAnimation { duration: Anim.ms(120) } }
        Loader {
            anchors.centerIn: parent
            active: Style.toggle.mark && root.shown
            sourceComponent: Icon { name: "object-select"; size: Math.round(Style.toggle.on.knob * 0.7); color: Style.toggle.on.fill }
        }
    }
    Press { down: ma.pressed && !ma.dragging; amount: Style.toggle.lens ? 1 : 0.92; waves: false }
    ThumbDrag {
        id: ma
        anchors.fill: parent; anchors.margins: -4; along: root
        onTapped: root.toggled(!root.checked)
        onPulled: root.pull = Math.max(root.on ? -root.travel : 0, Math.min(root.on ? 0 : root.travel, to - from))
        onDropped: {
            const to = root.shown
            if (to === root.on) return
            root.asked = to
            root.asking = true
            root.toggled(to)
        }
        onSettled: root.pull = 0
    }
}
