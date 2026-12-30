import QtQuick
import Kvarts 1.0

// A picture (the cover of a track) drawn in grain. `bands`: the sound, 32 numbers 0..1 that light up its lower edge.
//     GrainCover { anchors.fill: parent; source: Media.art; bands: Spectrum.resample(32); beat: Media.playing ? 1 : 0 }
// `ready` is false while there is no picture; the CPU renderer shows the picture as it is.
Item {
    id: root
    property url source
    property int grain: 7
    property var bands: []
    property real beat: 0
    Behavior on beat { NumberAnimation { duration: Anim.ms(400) } }
    property color color: Theme.inkBright
    property real grow: 1
    readonly property bool ready: pic.status === Image.Ready
    readonly property bool software: GraphicsInfo.api === GraphicsInfo.Software
    function play() { if (Anim.on && !Anim.less) coming.restart(); else grow = 1 }
    onReadyChanged: if (ready) play()
    NumberAnimation { id: coming; target: root; property: "grow"; from: 0; to: 1; duration: Anim.ms(850); easing.type: Easing.OutCubic }

    // small: a cell takes the light of what lies around its middle, not of one point
    Image { id: pic; anchors.fill: parent; source: root.source; visible: root.software; asynchronous: true; mipmap: false
            sourceSize.height: root.software ? 600 : Math.max(24, Math.round(root.height / root.grain)); fillMode: Image.PreserveAspectCrop }
    ShaderEffect {
        visible: !root.software && root.ready
        anchors.fill: parent
        property var source: pic
        property real cellSize: root.grain
        property size box: Qt.size(width, height)
        readonly property real ratio: height > 0 && pic.implicitHeight > 0 ? (width / height) / (pic.implicitWidth / pic.implicitHeight) : 1
        property size crop: ratio > 1 ? Qt.size(1, 1 / ratio) : Qt.size(ratio, 1)
        property real grow: root.grow
        property real bow: Theme.cutCorners ? 0 : 1
        property real turned: Theme.light ? 1 : 0
        property real beat: root.beat
        property color color: root.color
        function four(k) { const b = root.bands || []; return Qt.vector4d(b[k] || 0, b[k + 1] || 0, b[k + 2] || 0, b[k + 3] || 0) }
        property vector4d b0: four(0)
        property vector4d b1: four(4)
        property vector4d b2: four(8)
        property vector4d b3: four(12)
        property vector4d b4: four(16)
        property vector4d b5: four(20)
        property vector4d b6: four(24)
        property vector4d b7: four(28)
        fragmentShader: "graincover.frag.qsb"
    }
}
