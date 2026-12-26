pragma Singleton
import Quickshell
import QtQuick

// One place for every animation of the shell (Settings → Animations; a global theme sets them too).
//   Anim.fast / appear / change   the three speeds of the interface: take one of these first
//   Anim.ms(220)          a built-in duration scaled by the global speed (0 when animations are off)
//   Anim.dur("menu")      duration of an event's animation (anim.<event>_ms)
//   Anim.curve("menu")    its easing curve (anim.<event>_curve, a Qt Easing name)
// The animation itself is a package: anim.<event> names it, `Fx` plays it (see packages/animations).
Singleton {
    readonly property bool on: Config.get("anim.enabled", true)
    readonly property real scale: Config.get("anim.scale", 1)
    // the three speeds of the interface (kit.slint has the same): hover and press, something shows up, contents change
    readonly property int fast: ms(90)
    readonly property int appear: ms(170)
    readonly property int change: ms(210)
    function ms(base) { return on ? Math.round(base * scale) : 0 }
    function dur(event) { return ms(Config.get("anim." + event + "_ms", 160)) }
    function curve(event) { const c = Easing[Config.get("anim." + event + "_curve", "OutCubic")]; return c === undefined ? Easing.OutCubic : c }
}
