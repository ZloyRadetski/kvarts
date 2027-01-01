import QtQuick
import QtQuick.Shapes
import Kvarts 1.0
import Kvarts.Controls 1.0

// A folder as a thing: a back plate with a low tab, a pocket in front of it, and between them what is inside, as paper.
// Up to two of its pictures are prints in the pocket; a folder with no pictures shows the edges of blank sheets; an empty
// one shows nothing. Tone parts the two layers, not lines.
//     FolderShape { width: 158; count: 12; pictures: [FilePick.url(a), FilePick.url(b)]; lit: hover.hovered }
// `tint`: a colour a person gave to this folder (a tag), both layers take it; none by default.
// `lit`: the pointer is on it, the paper rises a little and the pocket gets lighter. The height follows the width.
Item {
    id: root
    property var pictures: []
    property int count: 0
    property bool lit: false
    property color tint: "transparent"
    implicitWidth: 158
    implicitHeight: Math.round(width * 0.62)

    readonly property real k: width / 200           // it is drawn on a field of 200 x 124
    readonly property var style: Style.folder
    readonly property real c: Math.min(20, Theme.radius * style.radius)   // the corner, on that field
    readonly property int shown: Math.min(2, (pictures || []).length)
    readonly property int brimY: Math.round(48 * k)   // the upper edge of the pocket, on a whole pixel

    // A solid folder stays solid: a see-through `front` is laid on the tone of the back. Where the back is see-through too,
    // the folder is glass, and the paper shows faintly through the pocket.
    function laid(front) { const b = Qt.color(style.back); return b.a > 0.99 ? Qt.tint(b, front) : Qt.color(front) }
    readonly property color first: Qt.color(style.back)
    readonly property color second: laid(style.front)
    // on a light theme the ramp of tones turns over: the pocket is still the lighter of the two, and paper stays light
    readonly property bool turned: Theme.light && first.hslLightness > second.hslLightness
    readonly property color paper: Theme.light ? Theme.well : style.sheet
    readonly property color backTone: dye(turned ? second : first, 0.5)
    readonly property color pocketTone: {
        const rest = dye(turned ? first : second, 0.72)
        if (!lit) return rest
        // a tag or a light theme would swallow the step of the style, so it is laid on as light
        return Theme.light || tint.a > 0 ? Qt.tint(rest, Theme.light ? Qt.alpha(Theme.well, 0.25) : Qt.alpha(Theme.inkBright, 0.1)) : laid(style.hover.front)
    }
    readonly property color edge: Qt.color(style.line).a === 0 ? "transparent" : Theme.light ? Qt.alpha(Theme.well, 0.7) : style.line
    function dye(colour, share) { return tint.a > 0 ? Qt.tint(colour, Qt.rgba(tint.r, tint.g, tint.b, share)) : colour }

    // a corner of size r (field units) towards (sx, sy): a slope or a quarter of a circle, by the theme
    function turn(sx, sy, r) {
        const x = sx * r * k, y = sy * r * k
        return Theme.cutCorners ? `l${x} ${y}` : `a${r * k} ${r * k} 0 0 1 ${x} ${y}`
    }
    // the tab runs down to the body of the back: a 45 degree face, or a soft S
    function slope() {
        return Theme.cutCorners ? `H${76 * k}L${90 * k} ${20 * k}` : `H${72 * k}C${84 * k} ${6 * k} ${83 * k} ${20 * k} ${96 * k} ${20 * k}`
    }
    // the upper edge of the pocket, from its left side to its right one
    function brim(y, inset) {
        return `M${4 * k + inset} ${y + c * k}${turn(1, -1, c)}H${(196 - c) * k}${turn(1, 1, c)}`
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: root.backTone; strokeColor: "transparent"; strokeWidth: -1
            PathSvg { path: `M${4 * root.k} ${(6 + root.c) * root.k}${root.turn(1, -1, root.c)}${root.slope()}H${(196 - root.c) * root.k}${root.turn(1, 1, root.c)}V${(120 - root.c) * root.k}${root.turn(-1, 1, root.c)}H${(4 + root.c) * root.k}${root.turn(-1, -1, root.c)}z` }
        }
    }

    // what is inside; it rises when the pointer comes
    Item {
        id: inside
        width: root.width; height: root.height
        property real rise: root.lit ? 5 * root.k : 0
        Behavior on rise { NumberAnimation { duration: Anim.appear; easing.type: Easing.OutCubic } }
        transform: Translate { y: -inside.rise }

        // blank sheets: there is something, but no picture of it (fixed pair, no Repeater churn on scroll)
        Cut {
            visible: root.shown === 0 && root.count > 1
            x: Math.round(22 * root.k); y: Math.round(30 * root.k)
            width: Math.round(148 * root.k); height: Math.round(40 * root.k)
            size: root.c * 0.45 * root.k
            fill: visible ? Qt.tint(root.paper, Qt.alpha(root.backTone, 0.45)) : "transparent"
        }
        Cut {
            visible: root.shown === 0 && root.count > 0
            x: Math.round(30 * root.k); y: Math.round(38 * root.k)
            width: Math.round(146 * root.k); height: Math.round(40 * root.k)
            size: root.c * 0.45 * root.k
            fill: visible ? Qt.tint(root.paper, Qt.alpha(root.backTone, 0.08)) : "transparent"
        }

        // prints: a light sheet with an even margin, so that a black or clear picture is still a picture
        Item {
            id: photo0
            visible: root.shown >= 1
            readonly property bool alone: root.shown === 1
            readonly property int margin: Math.max(1, Math.round(4.5 * root.k))
            x: Math.round((alone ? 38 : 20) * root.k)
            y: Math.round((alone ? 11 : 17) * root.k)
            width: Math.round((alone ? 124 : 90) * root.k); height: Math.round(70 * root.k)
            rotation: alone ? 0 : -3.5
            antialiasing: true
            Cut {
                anchors.fill: parent
                antialiasing: true
                size: root.c * 0.45 * root.k
                fill: photo0.visible ? root.paper : "transparent"
            }
            Image {
                x: photo0.margin; y: photo0.margin
                width: photo0.width - 2 * photo0.margin; height: Math.round(52 * root.k)
                source: photo0.visible ? (root.pictures[0] || "") : ""
                sourceSize.width: 256
                asynchronous: true; fillMode: Image.PreserveAspectCrop
                clip: true
                antialiasing: true
            }
        }
        Item {
            id: photo1
            visible: root.shown >= 2
            readonly property int margin: Math.max(1, Math.round(4.5 * root.k))
            x: Math.round(90 * root.k)
            y: Math.round(11 * root.k)
            width: Math.round(90 * root.k); height: Math.round(70 * root.k)
            rotation: 3.5
            antialiasing: true
            Cut {
                anchors.fill: parent
                antialiasing: true
                size: root.c * 0.45 * root.k
                fill: photo1.visible ? root.paper : "transparent"
            }
            Image {
                x: photo1.margin; y: photo1.margin
                width: photo1.width - 2 * photo1.margin; height: Math.round(52 * root.k)
                source: photo1.visible ? (root.pictures[1] || "") : ""
                sourceSize.width: 256
                asynchronous: true; fillMode: Image.PreserveAspectCrop
                clip: true
                antialiasing: true
            }
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: root.pocketTone; strokeColor: "transparent"; strokeWidth: -1
            PathSvg { path: `${root.brim(root.brimY, 0)}V${(120 - root.c) * root.k}${root.turn(-1, 1, root.c)}H${(4 + root.c) * root.k}${root.turn(-1, -1, root.c)}z` }
        }
        ShapePath {
            fillColor: "transparent"; strokeColor: root.edge; strokeWidth: root.edge.a > 0 ? 1 : -1
            PathSvg { path: root.brim(root.brimY + 0.5, 0) }
        }
    }
}
