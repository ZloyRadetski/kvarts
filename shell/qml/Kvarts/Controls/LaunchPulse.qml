import QtQuick
import Kvarts 1.0

// The feedback of an application that is starting: its icon breathes or bounces until the window is there
// (Settings → Animations, anim.launch = pulse | bounce | none). It draws nothing: apply its values to your icon.
//     LaunchPulse { id: lp; running: Windows.isLaunching(app) }
//     AppIcon { app: …; scale: lp.zoom; opacity: lp.fade; y: -lp.lift * size }
Item {
    id: root
    property bool running: false
    readonly property string style: Config.get("anim.launch", "pulse")
    readonly property bool active: running && Anim.on && style !== "none"
    readonly property bool bounce: style === "bounce" && !Anim.less
    readonly property real zoom: bounce ? 1 : 1 - 0.16 * p
    readonly property real fade: bounce ? 1 : 1 - 0.45 * p
    readonly property real lift: bounce ? 0.28 * p : 0      // in icon sizes, away from the screen edge
    property real p: 0                                      // 0 = at rest
    visible: false; width: 0; height: 0

    onActiveChanged: if (active) rest.stop(); else rest.restart()
    SequentialAnimation {
        running: root.active
        loops: Animation.Infinite
        NumberAnimation { target: root; property: "p"; to: 1; duration: Math.max(80, Anim.ms(root.bounce ? 300 : 480)); easing.type: root.bounce ? Easing.OutQuad : Easing.InOutSine }
        NumberAnimation { target: root; property: "p"; to: 0; duration: Math.max(80, Anim.ms(root.bounce ? 300 : 480)); easing.type: root.bounce ? Easing.InQuad : Easing.InOutSine }
        PauseAnimation { duration: root.bounce ? 90 : 0 }
    }
    // the window came in the middle of a beat: finish it softly
    NumberAnimation { id: rest; target: root; property: "p"; to: 0; duration: Anim.ms(150); easing.type: Easing.OutCubic }
}
