import QtQuick
import QtQuick.Shapes
import Kvarts 1.0

// A folder as a thing: a sheet with a tab, a pocket in front of it and up to two of its pictures looking out.
// The ruler on the pocket says how much is in it: a tick per item.
//     FolderShape { width: 158; count: 12; pictures: [FilePick.url(a), FilePick.url(b)]; lit: hover.hovered }
// `tint`: a colour a person gave to this folder (a tag), laid thinly over the grey one; none by default.
// `lit`: the pointer is on it, the pictures rise a little. The height follows the width.
Item {
    id: root
    property var pictures: []
    property int count: 0
    property bool lit: false
    property color tint: "transparent"
    readonly property color wash: tint.a > 0 ? Qt.rgba(tint.r, tint.g, tint.b, 0.42) : "transparent"
    implicitWidth: 158
    implicitHeight: Math.round(width * 0.62)
    readonly property real k: width / 200           // it is drawn on a field of 200 x 124
    readonly property real c: 8                     // the cut, on that field
    readonly property color edge: lit ? Theme.faint : Theme.plate

    // a corner from here to (dx, dy): a slope or a quarter of a circle, by the theme
    function turn(dx, dy) {
        const x = dx * k, y = dy * k
        return Theme.cutCorners ? `l${x} ${y}` : `a${c * k} ${c * k} 0 0 1 ${x} ${y}`
    }

    Shape {
        anchors.fill: parent
        ShapePath {
            fillColor: Qt.tint(Theme.button, root.wash); strokeColor: root.edge; strokeWidth: 1
            PathSvg { path: `M${8 * root.k} ${6 * root.k}h${56 * root.k}l${12 * root.k} ${12 * root.k}h${108 * root.k}${root.turn(8, 8)}v${88 * root.k}H${root.k}v${-100 * root.k}${root.turn(7, -8)}z` }
        }
    }
    Repeater {
        model: Math.min(2, (root.pictures || []).length)
        Item {
            id: card
            required property int index
            readonly property bool alone: root.pictures.length === 1
            x: (alone ? 46 : index ? 98 : 20) * root.k
            property real rise: root.lit ? 5 : 0
            Behavior on rise { NumberAnimation { duration: Anim.appear; easing.type: Easing.OutCubic } }
            y: (index ? 34 : 28) * root.k - rise
            width: (alone ? 108 : 82) * root.k; height: 56 * root.k
            Rectangle { anchors.fill: parent; color: Theme.well }
            Image {
                anchors.fill: parent
                source: root.pictures[card.index] || ""
                sourceSize.width: 256
                asynchronous: true; fillMode: Image.PreserveAspectCrop
            }
            Rectangle { anchors.fill: parent; color: "transparent"; border.color: Theme.faint; border.width: 1 }
        }
    }
    Shape {
        anchors.fill: parent
        ShapePath {
            fillColor: Qt.tint(root.lit ? Theme.raised : Theme.button, root.wash); strokeColor: root.edge; strokeWidth: 1
            PathSvg { path: `M${root.k} ${74 * root.k}${root.turn(8, -8)}h${182 * root.k}${root.turn(8, 8)}v${41 * root.k}${root.turn(-8, 8)}h${-182 * root.k}${root.turn(-8, -8)}z` }
        }
    }
    TickScale {
        visible: root.count > 0
        x: Math.round(14 * root.k); y: Math.round(105 * root.k)
        gap: 4; thickness: 1; major: 5
        width: Math.min(172 * root.k, root.count * gap - gap + thickness); height: 7
        track: Theme.faint
    }
}
