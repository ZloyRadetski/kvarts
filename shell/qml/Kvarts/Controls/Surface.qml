import QtQuick
import Kvarts 1.0

// The base of everything visible: a paper slab with a hairline and cut corners. It answers to the names of a
// Rectangle (color, radius, border.color, border.width), which packages set on it, and has no others of its own:
// a control built on it may call its properties as it likes.
// `material`: what a large slab is made of, by the style of the rice: panel, menu, popup, card, window, tip, notice.
//     Surface { material: "menu" }
// A material of glass is blurred by KWin behind the surface. There is no glass on glass: a surface that lies in one of glass
// is painted dense, and so are all when the effect is not there.
// `skin`: the look of a part, whose picture (if the rice has one) is the plate instead of the fill and the hairline.
Item {
    id: surface
    component Edge: QtObject {
        property color color: Theme.line
        property real width: Theme.border
    }
    property string material: ""
    readonly property var matter: Style.matter[material] || null
    readonly property bool glass: !!plate.item && plate.item.usable
    function onGlass() {
        for (let p = parent; p; p = p.parent) if (p.matter && p.matter.glass && p.onGlass) return true
        return false
    }
    property bool nested: false
    onParentChanged: nested = onGlass()
    Component.onCompleted: nested = onGlass()
    property real strength: 1           // of the material's own colour; what lies on the surface stays as it is
    readonly property color own: !matter ? Theme.paper : glass ? matter.fill : matter.dense
    property var tone: null             // the GlassTone of a window whose glass turns light: turns the fill and the hairline
    readonly property color plain: Qt.alpha(own, own.a * strength)
    property color color: tone ? tone.of(plain) : plain
    property real radius: Theme.radius * (matter ? matter.radius : 1)
    property int corners: Cut.All       // which corners `radius` is for, the rest are `others`
    property real others: 0
    property var skin: null
    property bool ring: false           // the hairline says something here: keep it over a picture
    property bool covered: false        // something else draws the plate
    // (a property of its own inside this Edge would silently break every `border.…:` of a user of Surface)
    readonly property color hairline: matter ? matter.line : Theme.line
    readonly property Edge border: Edge { color: surface.tone ? surface.tone.of(surface.hairline) : surface.hairline }

    Loader {
        id: plate
        anchors.fill: parent
        active: !!surface.matter && surface.matter.glass && Glass.active && !surface.nested
        sourceComponent: GlassPlate { matter: surface.matter; size: shape.drawn; corners: surface.corners; others: shape.othersDrawn }
    }
    readonly property var lit: glass && (matter.glow ?? 0) > 0 ? Window.window : null   // whose presses light it
    onLitChanged: if (lit) Glass.watch(lit)
    Skin { id: art; look: surface.skin; visible: !surface.covered }
    Cut {
        id: shape
        anchors.fill: parent
        visible: !surface.covered
        fill: art.drawn ? "transparent" : surface.color; size: surface.radius; corners: surface.corners; others: surface.others
        line: art.drawn && !surface.ring ? "transparent" : surface.border.color; lineWidth: surface.border.width
    }
}
