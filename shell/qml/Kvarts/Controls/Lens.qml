import QtQuick
import Kvarts 1.0

// A drop of clear glass over a part of this window: `over` is seen through it, a little larger and bent at the edge.
//     Lens { anchors.fill: knob; over: track; radius: height / 2; force: held ? 1 : 0 }
// `over` must not contain the lens. `force`: 0 is a flat pane that changes nothing, so it can be blown up and let down.
// Without shaders it is only a pale plate with an edge. Load it while it is needed: it makes a picture of what is under it.
Item {
    id: root
    property Item over: null
    property real radius: height / 2
    property real force: 1
    property real zoom: 1.12
    property real edge: Math.min(width, height) * 0.45
    property color light: Theme.inkBright
    readonly property bool flat: GraphicsInfo.api === GraphicsInfo.Software
    readonly property real pad: 4
    property var follow: null            // whatever else moves it over the thing: read again when that changes
    readonly property point at: over ? (follow, x, y, parent?.x, parent?.y, width, height, over.mapFromItem(root, 0, 0)) : Qt.point(0, 0)

    ShaderEffectSource {
        id: picture
        visible: false
        sourceItem: root.flat ? null : root.over
        sourceRect: Qt.rect(root.at.x - root.pad, root.at.y - root.pad, root.width + 2 * root.pad, root.height + 2 * root.pad)
    }
    ShaderEffect {
        anchors.fill: parent
        visible: !root.flat && !!root.over
        property var art: picture
        property size size: Qt.size(width, height)
        property real radius: Math.min(root.radius, width / 2, height / 2)
        property real pad: root.pad
        property real edge: root.edge
        property real force: root.force
        property real zoom: root.zoom
        property real cut: Theme.cutCorners ? 1 : 0
        property real ramp: Theme.continuousCorners ? 1 : 0
        property color light: root.light
        fragmentShader: "lens.frag.qsb"
    }
    Cut {
        anchors.fill: parent
        visible: root.flat
        size: root.radius; fill: Qt.alpha(root.light, 0.12); line: Qt.alpha(root.light, 0.6 * root.force)
    }
}
