import QtQuick
import QtQuick.Window

// One picture turns into another, drawn by a shader (change.frag): both items are taken as textures and drawn here instead.
// For the wallpaper, for the desktop opening out of the dark at login and for the login screen breaking up.
// Keep it only while the change runs (a Loader), so that nothing holds textures or draws when all is still.
//     PictureChange { anchors.fill: parent; from: oldItem; to: newItem; effect: "burn"; progress: p }
ShaderEffect {
    id: fx
    required property Item from
    required property Item to
    required property string effect
    // the order of the shader's `kind`
    readonly property var kinds: ["melt", "pixels", "glitch", "tv", "burn", "vortex", "ripple", "shatter", "drop", "heart", "curtain", "iris", "fade"]
    property real progress: 0
    property real seed: 0
    // it has been on the screen: the driver knows the shader and the pictures are taken. A movement started before that
    // would be half over, or all of it, by the first frame that is seen
    property bool drawn: false
    property int frames: 0
    Connections {
        target: fx.drawn ? null : fx.Window.window
        function onFrameSwapped() { if (++fx.frames > 1) fx.drawn = true }
    }
    // the old/new items stay as they were in the first frame, whatever they do meanwhile
    property bool still: false
    property bool stillTo: false
    // only "glitch" and "fade" are wanted: a small shader that starts at once (the whole one takes the driver half a second
    // the first time)
    property bool quick: false
    readonly property real kind: kinds.indexOf(effect)
    readonly property size size: Qt.size(width, height)
    property var oldPic: ShaderEffectSource { sourceItem: fx.from; hideSource: true; live: !fx.still }
    property var newPic: ShaderEffectSource { sourceItem: fx.to; hideSource: true; live: !fx.stillTo }
    fragmentShader: Qt.resolvedUrl(quick ? "change.glitch.frag.qsb" : "change.frag.qsb")
}
