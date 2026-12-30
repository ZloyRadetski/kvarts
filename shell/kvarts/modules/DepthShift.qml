import QtQuick

// A picture moved by its depth map (depth.frag): the wallpaper and, over it, the cut-out subject, both by one map, so
// that their edges stay together. Both pictures cover the item the way PreserveAspectCrop does. At no shift it draws
// the picture as it is, and it draws a frame only when something changes.
ShaderEffect {
    id: fx
    required property Image source          // the picture, or its cut-out
    required property Image map             // grey, white is near, the same shape as the picture
    property point push: Qt.point(0, 0)     // how far the nearest point moves beyond the farthest, in pixels
    property real still: 0.35                // the depth that does not move

    readonly property real shape: source.implicitHeight > 0 && height > 0 ? (width / height) / (source.implicitWidth / source.implicitHeight) : 1
    readonly property point crop: Qt.point(Math.min(1, shape), Math.min(1, 1 / shape))
    readonly property point shift: Qt.point(width > 0 ? push.x / width * crop.x : 0, height > 0 ? push.y / height * crop.y : 0)
    fragmentShader: Qt.resolvedUrl("depth.frag.qsb")
}
