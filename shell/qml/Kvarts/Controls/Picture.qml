import QtQuick
import Kvarts 1.0

// A picture with the corners of the theme over anything at all, a wallpaper too. The picture's own texture is drawn
// by a small shader: no layer and no mask, so it takes no more memory than a bare Image. (Over a plain colour
// `Cut { hole: true }` does the same; the CPU renderer has no shaders, there the corners stay square.)
//     Picture { width: 320; height: 200; source: FilePick.url(path); sourceSize.width: 640 }
// `whole`: all of the picture is seen instead of filling the box; `turn`: 0, 90, 180 or 270 degrees; `disc`: a circle.
Item {
    id: root
    property alias source: file.source
    property alias sourceSize: file.sourceSize
    property alias status: file.status
    property bool whole: false
    property bool disc: false
    property int turn: 0
    property real radius: Theme.radius
    readonly property bool sw: GraphicsInfo.api === GraphicsInfo.Software

    Item {
        id: frame
        anchors.centerIn: parent
        readonly property bool sideways: root.turn % 180 !== 0
        width: sideways ? root.height : root.width; height: sideways ? root.width : root.height
        rotation: root.turn
        Image {
            id: file
            anchors.fill: parent
            visible: root.sw
            autoTransform: true; asynchronous: true
            fillMode: root.whole ? Image.PreserveAspectFit : Image.PreserveAspectCrop
        }
        ShaderEffect {
            id: cut
            readonly property real wide: file.implicitHeight > 0 ? file.implicitWidth / file.implicitHeight : 1
            readonly property bool wider: frame.height > 0 && wide > frame.width / frame.height     // than its place
            visible: !root.sw && file.status === Image.Ready
            anchors.centerIn: parent
            width: root.whole && !wider ? frame.height * wide : frame.width
            height: root.whole && wider ? frame.width / wide : frame.height
            property var source: file
            readonly property size box: Qt.size(width, height)
            readonly property size part: root.whole ? Qt.size(1, 1) : wider ? Qt.size(frame.width / frame.height / wide, 1) : Qt.size(1, wide * frame.height / frame.width)
            readonly property real corner: Math.min(width, height) * (root.disc ? 0.5 : 0) || Math.max(0, Math.min(root.radius, Math.min(width, height) / 3))
            readonly property real bow: root.disc || !Theme.cutCorners ? 1 : 0
            fragmentShader: "picture.frag.qsb"
        }
    }
}
