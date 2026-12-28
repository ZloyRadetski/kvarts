import Quickshell
import QtQuick
import QtQuick.Effects
import Kvarts 1.0
import "glyphs.js" as Glyphs

// A symbolic icon of the icon theme, in a colour of ours (a theme's own may be dark on a dark surface).
// Uses crisp built-in 1.5px inline SVG glyphs when available (razor-sharp on both GL and software renderer),
// falling back to `-symbolic` theme icons colorized via MultiEffect (GL) or CPU Canvas (software).
Item {
    id: root
    property string name: ""
    property string fallback: ""
    property color color: Theme.ink
    property int size: 18
    property real weight: 1.5            // line width of a built-in glyph, in 16-unit steps
    readonly property bool sw: GraphicsInfo.api === GraphicsInfo.Software
    readonly property string builtinSvg: Glyphs.url(root.name, root.color, root.weight)

    readonly property string diskPath: {
        if (builtinSvg || !root.name) return ""
        if (root.name.startsWith("/")) return root.name
        const sym = root.name.endsWith("-symbolic") ? "" : Icons.path(root.name + "-symbolic")
        return sym || Icons.path(root.name) || (root.fallback ? Icons.path(root.fallback) : "")
    }
    readonly property string src: {
        if (builtinSvg) return builtinSvg
        if (diskPath) return FilePick.url(diskPath)
        if (!root.name) return ""
        return Quickshell.iconPath(root.name, root.fallback || true)
    }

    implicitWidth: size; implicitHeight: size

    Image {
        id: img
        anchors.fill: parent
        visible: root.builtinSvg !== "" || (root.sw && !swCanvas.drawn)
        asynchronous: root.builtinSvg === "" && Icons.apart(source)
        smooth: true
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        source: root.src
    }

    MultiEffect {
        anchors.fill: parent
        visible: root.builtinSvg === "" && !root.sw && img.status === Image.Ready
        source: img
        brightness: 1
        colorization: 1
        colorizationColor: root.color
    }

    Canvas {
        id: swCanvas
        anchors.fill: parent
        property bool drawn: false
        property string loadedUrl: ""
        visible: root.builtinSvg === "" && root.sw && drawn

        function sync() {
            if (!root.sw) return
            const u = root.diskPath ? FilePick.url(root.diskPath) : ""
            if (loadedUrl && loadedUrl !== u) {
                unloadImage(loadedUrl)
                loadedUrl = ""
                drawn = false
            }
            if (!u) { drawn = false; return }
            if (isImageLoaded(u)) {
                requestPaint()
            } else {
                loadedUrl = u
                loadImage(u)
            }
        }

        Component.onCompleted: sync()
        onImageLoaded: requestPaint()
        onVisibleChanged: if (visible) requestPaint()
        Connections {
            target: root
            function onSwChanged() { swCanvas.sync() }
            function onDiskPathChanged() { swCanvas.sync() }
            function onColorChanged() { if (root.sw) swCanvas.requestPaint() }
        }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const u = root.diskPath ? FilePick.url(root.diskPath) : ""
            if (!u || !isImageLoaded(u) || width <= 0 || height <= 0) {
                drawn = false
                return
            }
            ctx.drawImage(u, 0, 0, width, height)
            ctx.globalCompositeOperation = "source-in"
            ctx.fillStyle = root.color
            ctx.fillRect(0, 0, width, height)
            drawn = true
        }
    }
}
