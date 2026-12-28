import QtQuick
import Kvarts 1.0

// The small picture of a notification: the one it came with (an avatar, a cover, a shot) with the program's icon in
// its corner, or only the program's icon.
//     NotePicture { note: modelData; size: 32 }
// `wide`: a landscape picture may take up to 1.6 of the height, as in a list of the history.
Item {
    id: root
    property var note: ({})
    property int size: 32
    property bool wide: false
    readonly property bool has: (note.image_w || 0) > 0
    implicitHeight: size
    implicitWidth: has && wide && note.image_w > note.image_h ? Math.min(size * 1.6, size * note.image_w / note.image_h) : size

    CoverArt {
        id: art
        visible: root.has
        anchors.fill: parent
        note: "image-x-generic-symbolic"
        source: root.has ? FilePick.url(root.note.image) : ""
    }
    AppIcon {
        readonly property bool badge: root.has
        visible: !badge || root.size >= 32 && !(root.note.files || []).length
        app: root.note.app || ""
        icon: root.note.icon || (badge ? "" : root.note.image) || ""
        size: badge ? Math.round(root.size * 0.42) : root.size
        x: badge ? root.width - width + 3 : 0
        y: badge ? root.height - height + 3 : 0
    }
    Icon {
        visible: root.has && root.note.kind === "recording"
        anchors.centerIn: parent; name: "media-playback-start-symbolic"; size: root.size * 0.5; color: "#ffffff"     // data: white on a picture
    }
}
