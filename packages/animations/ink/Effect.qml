import QtQuick
// Animation effect (see packages/animations/README.md). The picture is made by ink.frag: it shows the item
// through a ragged blot with drops around it. After editing the shader, rebuild its compiled form:
//     qsb --qt6 -o ink.frag.qsb ink.frag
QtObject {
    property real p: 1
    property bool entering: true
    property real dirX: 0
    property real dirY: 1
    property real w: 0
    property real h: 0
    readonly property real opacity: 1
    readonly property real scale: 1
    readonly property real dx: 0
    readonly property real dy: 0
    readonly property url shader: Qt.resolvedUrl("ink.frag.qsb")
    // a splash needs longer than a fade to be seen: the chosen duration is multiplied by this
    readonly property real stretch: 2.2
}
