import Quickshell
import QtQuick
import Kvarts 1.0
import "glyphs.js" as Glyphs

// Icon for a desktop-file id / window class.
// Priority: explicit `icon` -> `Windows.iconFor(app)` (resolved by kvarts-wmd from .desktop, theme, AppImage, Wine)
// -> `Icons.app(app)` (its entry on disk) -> desktop entry icon / app name via `Icons.path` (fresh, case-insensitive, theme > pixmaps) or `Quickshell.iconPath`
// -> generic `application-x-executable` -> a drawing of our own, when the icon theme has not even that.
Item {
    id: root
    property string app
    property string icon: ""        // explicit icon name or path, wins over lookup
    property int size: 24
    implicitWidth: size; implicitHeight: size

    readonly property var entry: Apps.entry(app)
    readonly property string entryIcon: {
        const ei = entry ? entry.icon : ""
        if (!ei) return ""
        if (ei.startsWith("/")) {
            const checked = Icons.path(ei)
            if (Icons.found[ei] === "") return ""
            return checked || ei
        }
        return ei
    }
    readonly property string wmIcon: icon ? "" : Windows.iconFor(app)
    readonly property string name: icon || wmIcon || Icons.app(app) || entryIcon || app
    readonly property string last: {
        const clean = String(app || "").replace(/\.desktop$/i, "")
        const parts = clean.split(".")
        return parts.length > 1 ? parts[parts.length - 1] : ""
    }

    function lookup(n) {
        if (!n) return ""
        if (n.startsWith("/")) return Icons.url(n)
        const disk = Icons.path(n)
        if (disk) return Icons.url(disk)
        return Quickshell.iconPath(n, true)
    }

    readonly property string resolved: {
        if (name.startsWith("/")) return Icons.url(name)
        return lookup(name)
            || (app && app !== name ? lookup(app) : "")
            || (last && last !== name && last !== app ? lookup(last) : "")
    }

    readonly property string generic: lookup("application-x-executable") || Glyphs.url("kind-program", Theme.dim, 1)

    Image {
        id: img
        anchors.fill: parent
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        smooth: true; mipmap: true; asynchronous: Icons.apart(source); cache: true
        retainWhileLoading: true       // a changed icon takes the place of the old one without a blink
        source: root.resolved || root.generic
    }
    Image {
        anchors.fill: parent
        visible: img.status === Image.Error
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        smooth: true; mipmap: true; asynchronous: Icons.apart(source); cache: true
        source: img.status === Image.Error ? root.generic : ""
    }
}
