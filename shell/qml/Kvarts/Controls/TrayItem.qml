import Quickshell
import QtQuick
import QtQuick.Effects
import Kvarts 1.0
import "glyphs.js" as Glyphs

// One StatusNotifier item (from Tray.items): left = activate, middle = secondary, right = menu, wheel = scroll.
// From the keyboard: Enter or Space is a left click, the Menu key a right one. A program that asks for attention gets a
// red mark with "!", which is also said aloud.
Item {
    id: root
    required property var item        // SystemTrayItem
    required property var window      // dock window (popup parent)
    property bool tabFocus: true
    width: 30; height: 36
    readonly property string label: item.tooltipTitle || item.title || item.id

    readonly property bool attention: Tray.needsAttention(item)
    readonly property color fg: Glass.ink(root.window, Theme.ink)

    // Quickshell hands out `image://icon/<name>[?path=...]` for SNI IconName and `image://qsimage/...` for IconPixmap.
    // Theme names without a custom IconThemePath go through `Icons.path` so they follow the active icon theme
    // (breeze-dark vs breeze, user theme, Flatpak exports, fresh disk state) instead of the panel's fallback QS_ICON_THEME.
    readonly property string rawIcon: String(root.item && root.item.icon || "")
    readonly property bool isThemeIcon: rawIcon.startsWith("image://icon/")
    readonly property bool hasCustomPath: isThemeIcon && rawIcon.indexOf("?path=") >= 0
    readonly property string iconName: {
        if (!isThemeIcon) return ""
        const rest = rawIcon.slice("image://icon/".length)
        const q = rest.indexOf("?")
        const raw = q >= 0 ? rest.slice(0, q) : rest
        try { return decodeURIComponent(raw) } catch (e) { return raw }
    }
    readonly property bool isSymbolic: iconName.endsWith("-symbolic")
    readonly property string diskIcon: iconName && !hasCustomPath ? Icons.path(iconName) : ""
    readonly property string primarySource: diskIcon ? Icons.url(diskIcon) : rawIcon
    readonly property bool missingThemeIcon: isThemeIcon && !hasCustomPath && Icons.found[iconName] === "" && Quickshell.iconPath(iconName, true) === ""
    readonly property bool useIcon: isSymbolic && !hasCustomPath && !missingThemeIcon
    readonly property bool failed: useIcon ? false : (!primarySource || img.status === Image.Error || missingThemeIcon)
    readonly property string fallbackSource: {
        if (!failed) return ""
        if (iconName) {
            const byName = Icons.path(iconName)
            if (byName && Icons.url(byName) !== primarySource) return Icons.url(byName)
        }
        const id = String(root.item && root.item.id || "")
        if (id && !/^chrome_status_icon/.test(id)) {
            const appDisk = Icons.app(id) || Icons.path(id)
            if (appDisk) return Icons.url(appDisk)
        }
        const name = Tray.nameOf(root.item)
        if (name && name !== id) {
            const byNameApp = Icons.app(name)
            if (byNameApp) return Icons.url(byNameApp)
        }
        return Glyphs.url("kind-program", root.fg, 1)
    }

    Cut { anchors.centerIn: parent; width: 28; height: 28; size: Theme.rCtl; fill: Glass.ink(root.window, ma.pressed ? Style.quiet.press.fill : ma.hovered ? Style.quiet.hover.fill : Style.quiet.fill)
          Glide { on: ma.hovered; radius: Theme.rCtl } }
    // Monochrome `-symbolic` tray icons (e.g. Telegram's org.telegram.desktop-*-symbolic) go through `Icon` so they
    // follow the panel ink on both GL and software renderers, light/dark themes, and Liquid Glass over bright wallpapers.
    Icon {
        anchors.centerIn: parent
        visible: root.useIcon
        size: 18
        name: root.useIcon ? root.iconName : ""
        color: root.fg
    }
    Image {
        id: img
        anchors.centerIn: parent
        width: 18; height: 18
        visible: !root.useIcon && !root.failed && !symTint.active
        sourceSize: Qt.size(36, 36)
        smooth: true; mipmap: true
        asynchronous: String(source).startsWith("file://")
        retainWhileLoading: true
        source: root.useIcon ? "" : root.primarySource
    }
    Loader {
        id: symTint
        anchors.fill: img
        active: root.isSymbolic && !root.useIcon && !root.failed && img.status === Image.Ready && GraphicsInfo.api !== GraphicsInfo.Software
        sourceComponent: MultiEffect {
            source: img
            brightness: 1
            colorization: 1
            colorizationColor: root.fg
        }
    }
    Image {
        anchors.centerIn: parent
        width: 18; height: 18
        visible: root.failed
        sourceSize: Qt.size(36, 36)
        smooth: true; mipmap: true
        asynchronous: String(source).startsWith("file://")
        source: root.fallbackSource
    }
    Rectangle {    // attention: a sign, not only a colour
        visible: root.attention
        width: Theme.fMicro + 2; height: width; radius: width / 2; color: Theme.red
        anchors { right: parent.right; top: parent.top; rightMargin: 2; topMargin: 4 }
        Text { anchors.centerIn: parent; text: "!"; color: Theme.paper; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.weight: Font.Bold }
    }

    Press { down: ma.pressed; amount: 0.88 }
    HitArea {
        id: ma
        anchors.fill: parent
        tabFocus: root.tabFocus
        name: root.label; description: root.attention ? I18n.tr("Needs attention") : ""
        gap: -2
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        wheels: true
        onClicked: { hint.dismiss(); if (root.item.onlyMenu) menu.toggle(); else Tray.activate(root.item) }
        onMiddleClicked: { hint.dismiss(); Tray.secondaryActivate(root.item) }
        onRightClicked: { hint.dismiss(); menu.toggle() }
        onWheel: w => Tray.scroll(root.item, w.angleDelta.y)
    }

    BarTip {
        id: hint
        item: root; bar: root.window
        hovered: ma.hovered || ma.activeFocus
        title: root.label
        // the protocol allows markup in the description: shown as plain words
        sub: String(root.item.tooltipDescription || "").replace(/<[^>]*>/g, " ").trim()
    }
    ContextMenu {
        id: menu
        item: root; bar: root.window
        handle: root.item.hasMenu ? Tray.menu(root.item) : null
        // an application that offers no menu still answers a right click
        rows: [{ text: I18n.tr("Open"), run: () => Tray.activate(root.item) }]
    }
}
