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

    readonly property bool isDir: !!entry && entry.is_dir
    readonly property bool pictured: !!entry && (entry.kind === "image" || entry.kind === "video")
    readonly property bool isSheet: !!entry && !entry.is_dir && !pictured
    readonly property bool isSvg: !!entry && entry.ext === "svg"
    property var known: null
    property int thumbRev: 0
    property bool everDir: false
    property bool everSheet: false
    property bool everPictured: false
    property real _dirW: 0
    property real _sheetW: 0

    function _syncKnown() {
        const k = entry && picker ? picker.peekOf(entry.path) : null
        if (k !== known) known = k
    }
    function _syncSizes() {
        if (isDir) _dirW = Math.min(width, height * 200 / 124)
        else if (isSheet) _sheetW = Math.min(width, height * 120 / 156)
    }
    onEntryChanged: _syncKnown()
    onPickerChanged: _syncKnown()
    onWidthChanged: _syncSizes()
    onHeightChanged: _syncSizes()
    onIsDirChanged: if (isDir) { everDir = true; _syncSizes() }
    onIsSheetChanged: if (isSheet) { everSheet = true; _syncSizes() }
    onPicturedChanged: if (pictured) everPictured = true
    Component.onCompleted: {
        if (isDir) everDir = true
        if (isSheet) everSheet = true
        if (pictured) everPictured = true
        _syncSizes()
        _syncKnown()
    }

    readonly property string thumb: entry && pictured && thumbRev >= 0 ? picker.thumbOf(entry.path) || entry.thumb || "" : ""
    // a thumbnail is 256 px at most: a larger place takes the file itself, when it is not a heavy one
    readonly property string file: thumb !== "" && entry.kind === "image" && !isSvg && (root.whole || Math.max(width, height) > 360) && entry.size < 6e6 ? entry.path : thumb

    Connections {
        target: root.picker
        enabled: !!root.entry
        function onThumbReady(path, thumb) {
            if (root.entry && (path === root.entry.path || (root.isDir && root.known && (root.known.pics || []).indexOf(path) >= 0))) root.thumbRev += 1
        }
        function onPeekItems(updated) {
            if (root.entry && updated[root.entry.path]) root._syncKnown()
        }
    }

    Loader {
        anchors.centerIn: parent
        active: root.everDir
        visible: root.isDir
        sourceComponent: FolderShape {
            width: root._dirW; height: width * 124 / 200
            lit: root.lit; tint: root.tint
            count: root.isDir && root.known ? root.known.count || 0 : 0
            pictures: root.isDir && root.thumbRev >= 0 && root.known ? (root.known.pics || []).map(p => root.picker.thumbOf(p)).filter(t => t).map(t => FilePick.url(t)) : []
        }
    }

    Loader {
        anchors.centerIn: parent
        active: root.everSheet
        visible: root.isSheet
        sourceComponent: FileSheet {
            width: root._sheetW; height: width * 156 / 120
            ext: root.isSheet && root.entry ? root.entry.ext || "" : ""
            kind: root.isSheet && root.entry ? root.entry.kind : ""
            lines: root.isSheet && root.known ? root.known.lines || [] : []
        }
    }

    Loader {
        anchors.fill: parent
        active: root.everPictured
        visible: root.pictured
        sourceComponent: Item {
            id: picBox
            // where the picture really is, for what is written over it
            readonly property rect at: root.whole && image.status === Image.Ready
                ? Qt.rect((width - image.paintedWidth) / 2, (height - image.paintedHeight) / 2, image.paintedWidth, image.paintedHeight) : Qt.rect(0, 0, width, height)
            Cut {
                anchors.fill: parent
                visible: root.pictured && image.status !== Image.Ready && !root.whole
                size: Theme.rCtl; fill: Theme.button
                Icon { anchors.centerIn: parent; name: root.entry && root.entry.kind === "video" ? "video-display" : "wallpaper"; size: 20; color: Theme.faint }
            }
            Item {
                x: picBox.at.x; y: picBox.at.y; width: picBox.at.width; height: picBox.at.height
                Checker {
                    anchors.fill: parent
                    visible: root.pictured && image.status === Image.Ready && !!root.entry && ["png", "svg", "webp", "gif", "avif", "ico"].indexOf(root.entry.ext) >= 0
                }
            }
            Image {
                id: image
                anchors.fill: parent
                fillMode: root.whole ? Image.PreserveAspectFit : Image.PreserveAspectCrop
                asynchronous: true
                cache: root.file === root.thumb
                smooth: true
                sourceSize: root.isSvg
                    ? Qt.size(Math.max(128, Math.ceil(root.width / 128) * 128), Math.max(128, Math.ceil(root.height / 128) * 128))
                    : root.file !== root.thumb
                        ? Qt.size(Math.max(200, Math.ceil(root.width / 200) * 200), Math.max(200, Math.ceil(root.height / 200) * 200) * 2)
                        : undefined
                source: root.pictured && root.file !== "" ? FilePick.url(root.file) : ""
            }
            Cut {
                x: picBox.at.x; y: picBox.at.y; width: picBox.at.width; height: picBox.at.height
                visible: root.pictured && image.status === Image.Ready
                hole: true; size: Theme.rCtl; fill: root.back
            }
        }
    }
}
