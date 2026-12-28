// Minimal snap preview: crisp hairline border, no fill, fast fade.
import QtQuick
import QtQuick.Window as QuickWindow
import org.kde.kirigami as Kirigami

QuickWindow.Window {
    id: window

    readonly property int duration: Math.round(Kirigami.Units.shortDuration)
    readonly property int inset: 6

    flags: Qt.BypassWindowManagerHint | Qt.FramelessWindowHint
    color: "transparent"
    x: outline.unifiedGeometry.x
    y: outline.unifiedGeometry.y
    width: outline.unifiedGeometry.width
    height: outline.unifiedGeometry.height
    visible: outline.active

    Rectangle {     // own: drawn inside KWin, where the shared parts are not
        x: outline.geometry.x - outline.unifiedGeometry.x + window.inset
        y: outline.geometry.y - outline.unifiedGeometry.y + window.inset
        width: Math.max(0, outline.geometry.width - 2 * window.inset)
        height: Math.max(0, outline.geometry.height - 2 * window.inset)
        radius: 4
        color: "transparent"
        border.width: 1.5
        border.color: Qt.alpha(Kirigami.Theme.highlightColor, 0.9)
        opacity: window.visible ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: window.duration; easing.type: Easing.OutQuad } }
    }
}
