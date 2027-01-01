import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The picture of an entry: a folder with what is in it, the picture itself, or a sheet of paper.
Item {
    id: root
    required property var picker
    required property var entry
    property color back: Theme.paper           // what lies behind: the corners are cut with it
    property bool lit: false
    property color tint: "transparent"         // the colour of a folder with a tag
    property bool whole: false                 // the whole picture, not cut to the place

    readonly property var known: picker.peekRev >= 0 && entry ? picker.peekOf(entry.path) : null
    readonly property bool pictured: !!entry && (entry.kind === "image" || entry.kind === "video")
    property int thumbRev: 0
    readonly property string thumb: entry && pictured && thumbRev >= 0 ? picker.thumbOf(entry.path) || entry.thumb || "" : ""
    // a thumbnail is 256 px at most: a larger place takes the file itself, when it is not a heavy one
    readonly property string file: thumb !== "" && entry.kind === "image" && Math.max(width, height) > 300 && entry.size < 6e6 ? entry.path : thumb
    // where the picture really is, for what is written over it
    readonly property rect at: whole && image.status === Image.Ready
        ? Qt.rect((width - image.paintedWidth) / 2, (height - image.paintedHeight) / 2, image.paintedWidth, image.paintedHeight) : Qt.rect(0, 0, width, height)

    Connections {
        target: root.picker
        enabled: root.pictured || !!(root.known && root.known.pics)
        function onThumbReady(path, thumb) {
            if (path === root.entry.path || (root.known && (root.known.pics || []).indexOf(path) >= 0)) root.thumbRev += 1
        }
    }

    Loader {
        anchors.centerIn: parent
        active: !!root.entry && root.entry.is_dir
        sourceComponent: FolderShape {
            width: Math.min(root.width, root.height * 200 / 124); height: width * 124 / 200
            lit: root.lit; tint: root.tint
            count: root.known ? root.known.count || 0 : 0
            pictures: root.thumbRev >= 0 && root.known ? (root.known.pics || []).map(p => root.picker.thumbOf(p)).filter(t => t).map(t => FilePick.url(t)) : []
        }
    }

    Loader {
        anchors.centerIn: parent
        active: !!root.entry && !root.entry.is_dir && !root.pictured
        sourceComponent: FileSheet {
            width: Math.min(root.width, root.height * 120 / 156); height: width * 156 / 120
            ext: root.entry.ext || ""
            kind: root.entry.kind
            lines: root.known ? root.known.lines || [] : []
        }
    }

    Item {
        anchors.fill: parent
        visible: root.pictured
        Cut {
            anchors.fill: parent
            visible: image.status !== Image.Ready && !root.whole
            size: Theme.rCtl; fill: Theme.button
            Icon { anchors.centerIn: parent; name: root.entry && root.entry.kind === "video" ? "video-display" : "wallpaper"; size: 20; color: Theme.faint }
        }
        Item {
            x: root.at.x; y: root.at.y; width: root.at.width; height: root.at.height
            Checker {
                anchors.fill: parent
                visible: image.status === Image.Ready && !!root.entry && ["png", "svg", "webp", "gif", "avif", "ico"].indexOf(root.entry.ext) >= 0
            }
        }
        Image {
            id: image
            anchors.fill: parent
            fillMode: root.whole ? Image.PreserveAspectFit : Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: true
            sourceSize: root.file !== root.thumb
                ? Qt.size(Math.max(200, Math.ceil(root.width / 200) * 200), Math.max(200, Math.ceil(root.height / 200) * 200) * 2)
                : undefined
            source: root.file !== "" ? FilePick.url(root.file) : ""
        }
        Cut {
            x: root.at.x; y: root.at.y; width: root.at.width; height: root.at.height
            visible: image.status === Image.Ready
            hole: true; size: Theme.rCtl; fill: root.back
        }
    }
}
