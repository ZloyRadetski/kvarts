import Quickshell
import QtQuick
import Kvarts 1.0

// Icon for a desktop-file id / window class.
// Priority: explicit `icon` -> `Windows.iconFor(app)` (resolved by kvarts-wmd from .desktop, theme, AppImage, Wine)
// -> desktop entry icon / app name via `Icons.path` (fresh, case-insensitive, theme > pixmaps) or `Quickshell.iconPath`
// -> generic `application-x-executable`.
Item {
    id: root
    property string app
    property string icon: ""        // explicit icon name or path, wins over lookup
    property int size: 24
    implicitWidth: size; implicitHeight: size

    readonly property var entry: Apps.entry(app)
    readonly property string wmIcon: icon ? "" : Windows.iconFor(app)
    readonly property string name: icon || wmIcon || (entry ? entry.icon : "") || app
    readonly property string last: {
        const clean = String(app || "").replace(/\.desktop$/i, "")
        const parts = clean.split(".")
        return parts.length > 1 ? parts[parts.length - 1] : ""
    }

    function lookup(n) {
        if (!n) return ""
        if (n.startsWith("/")) return FilePick.url(n)
        const disk = Icons.path(n)
        if (disk) return FilePick.url(disk)
        return Quickshell.iconPath(n, true)
    }

    readonly property string resolved: {
        if (name.startsWith("/")) return FilePick.url(name)
        return lookup(name)
            || (app && app !== name ? lookup(app) : "")
            || (last && last !== name && last !== app ? lookup(last) : "")
    }

    Image {
        id: img
        anchors.fill: parent
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        smooth: true; mipmap: true; asynchronous: true; cache: true
        source: root.resolved || Quickshell.iconPath("application-x-executable")
    }
    Image {
        anchors.fill: parent
        visible: img.status === Image.Error
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        smooth: true; mipmap: true; asynchronous: true; cache: true
        source: img.status === Image.Error ? Quickshell.iconPath("application-x-executable") : ""
    }
}
