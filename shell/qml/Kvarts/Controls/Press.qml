import QtQuick
import Kvarts 1.0

// Tactile feel: the button shrinks a little while it is held and springs back on release. A style may have it swell
// instead (`[part.press] swell`).
// Put it inside any button; it follows the animation settings (off = no change at all).
//     Press { down: ma.pressed }                       // the parent shrinks
//     Press { target: plate; down: ma.pressed; amount: 0.9 }
// If the style wants a wave from the place of the press, it is laid over the target here too, in the target's own shape or in
// that of the first plate inside it; `waves: false` keeps it out.
Item {
    id: root
    property Item target: parent
    property bool down: false
    property real amount: 0.94            // the size while held, of a button that shrinks
    property bool waves: true
    visible: false; width: 0; height: 0

    readonly property real held: {
        const swell = Style.press.swell
        if (swell <= 0 || Anim.less) return 1 - (1 - amount) * Math.abs(swell)
        // a wide button grows by a few pixels, not by a share of its width
        const wide = target ? Math.max(1, target.width, target.height) : 1
        return 1 + Math.min((1 - amount) * swell, 8 / wide)
    }
    property real k: down ? held : 1
    Behavior on k { NumberAnimation { duration: root.down ? Anim.ms(70) : Anim.ms(150); easing.type: root.down ? Easing.OutQuad : Easing.OutBack } }
    Binding { target: root.target; property: "scale"; value: root.k; when: root.target !== null && (root.k !== 1 || root.down) }

    readonly property bool wet: waves && Style.wave.strength > 0 && Anim.on && !Anim.less && GraphicsInfo.api !== GraphicsInfo.Software
    property Item wave: null
    // what has the shape: the target, or the first plate in it
    function plate() {
        const shape = i => i.drawn !== undefined || i.radius !== undefined
        if (shape(target)) return target
        for (const i of target.children) if (shape(i) && i.visible) return i
        return target
    }
    function pour() {
        if (wave) wave.destroy()
        wave = wet && target ? drop.createObject(target, { plate: plate() }) : null
    }
    onWetChanged: pour()
    onTargetChanged: pour()
    Component.onCompleted: if (!wave) pour()
    Component { id: drop; Wave { down: root.down } }
}
