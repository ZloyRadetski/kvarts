import QtQuick
import QtQuick.Effects
import Kvarts 1.0

// A cover with the theme's corners. A new picture fades in over the old one; with no picture a note is drawn.
// `note`: another icon for "no picture". `bars`: three small bars in the corner dance while it plays.
//     CoverArt { source: Media.art; playing: Media.playing; width: 64; height: 64 }
Item {
    id: root
    property string source: ""
    property string note: "audio-x-generic-symbolic"
    property bool playing: false
    property bool bars: false
    property real radius: Theme.rTile
    readonly property bool sw: GraphicsInfo.api === GraphicsInfo.Software
    readonly property bool ready: front.status === Image.Ready

    onSourceChanged: {
        back.source = front.status === Image.Ready ? front.source : ""
        front.opacity = 0
        front.source = source
        if (front.status === Image.Ready) fade.restart()
    }
    Component.onCompleted: { front.source = source; front.opacity = 1 }

    Item {
        id: art
        anchors.fill: parent
        layer.enabled: !root.sw && root.radius > 0
        layer.effect: MultiEffect { maskEnabled: true; maskSource: mask; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
        Rectangle { anchors.fill: parent; color: Theme.raised }
        Icon { anchors.centerIn: parent; visible: !root.ready && back.status !== Image.Ready; name: root.note
               size: Math.max(14, Math.min(root.width, root.height) * 0.38); color: Theme.faint }
        Image { id: back; anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize: Qt.size(root.width * 2, root.height * 2) }
        Image {
            id: front; anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize: Qt.size(root.width * 2, root.height * 2)
            onStatusChanged: if (status === Image.Ready) fade.restart()
        }
        NumberAnimation { id: fade; target: front; property: "opacity"; to: 1; duration: Anim.ms(360); easing.type: Easing.OutCubic
                          onFinished: back.source = "" }
    }
    Cut { id: mask; anchors.fill: parent; fill: "white"; size: root.radius; visible: false; layer.enabled: true }   // data: a mask

    Row {
        visible: root.bars
        anchors { right: parent.right; bottom: parent.bottom; margins: Math.max(3, root.width * 0.07) }
        spacing: 2
        opacity: root.playing ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Anim.appear } }
        Repeater {
            model: 3
            Rectangle {
                required property int index
                readonly property real peak: Math.max(6, root.height * 0.2)
                width: Math.max(2, root.width * 0.045); color: "#ffffff"     // data: white on the cover picture
                anchors.bottom: parent.bottom
                height: peak * 0.4
                SequentialAnimation on height {
                    running: root.bars && root.playing && root.visible && Anim.on; loops: Animation.Infinite
                    NumberAnimation { to: peak; duration: 260 + index * 90; easing.type: Easing.InOutSine }
                    NumberAnimation { to: peak * 0.3; duration: 300 + index * 70; easing.type: Easing.InOutSine }
                }
            }
        }
    }
}
