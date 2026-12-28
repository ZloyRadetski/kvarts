import QtQuick
import Kvarts 1.0

// The colours of what lies right on glass that turns light or dark with what is behind it (`flip` of a material). KWin's
// effect decides and says so in `Glass.lights`; a window with such glass has one of these and paints through it:
//     readonly property GlassTone tone: GlassTone { scope: "kvarts-dock"; screen: win.screen }
//     Text { color: win.tone.of(Theme.ink) }
// A part of a panel does not know whether its panel has one: `Glass.ink(bar, Theme.ink)`.
QtObject {
    id: root
    property string scope: ""           // the name of the window's layer
    property var screen: null
    readonly property bool light: Glass.active && !!screen && Glass.lights[scope + "@" + screen.name] === 1
    property real way: light ? 1 : 0    // from the theme's colours (0) to the turned ones
    Behavior on way { enabled: Anim.on; NumberAnimation { duration: Anim.ms(260) } }      // as long as the glass takes

    // The turned colour is the same hue, as dark as the other is light. crates/kvarts-config/src/theme.rs counts its contrast
    function of(colour) {
        const c = Qt.color(colour)
        if (way <= 0) return c
        const t = Qt.hsla(Math.max(0, c.hslHue), c.hslSaturation, (1 - c.hslLightness) * 0.8, c.a)
        const mix = (a, b) => a + (b - a) * way
        return Qt.rgba(mix(c.r, t.r), mix(c.g, t.g), mix(c.b, t.b), c.a)
    }
}
