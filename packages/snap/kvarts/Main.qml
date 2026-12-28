// Kvarts snap preview: a card in the accent colour, with the corners of a window, that grows out of the window to where
// it will land. KWin draws it (kwinrc [Outline] QmlPath, put in place by `kvarts-snap`) and reads this file once, on the
// first drag of the session. Theme, Anim and the controls come from `kit` (scripts/kvarts-kwin-kit).
import QtQuick
import QtQuick.Window as QuickWindow
import "kit"

QuickWindow.Window {
    id: window

    readonly property int duration: Anim.ms(320)
    readonly property int inset: Theme.s2
    property bool animate: false

    flags: Qt.BypassWindowManagerHint | Qt.FramelessWindowHint
    color: "transparent"
    x: outline.unifiedGeometry.x
    y: outline.unifiedGeometry.y
    width: outline.unifiedGeometry.width
    height: outline.unifiedGeometry.height
    visible: outline.active

    // `g` is in screen coordinates, the card in the window's
    function place(g, gap) {
        card.x = g.x - outline.unifiedGeometry.x + gap
        card.y = g.y - outline.unifiedGeometry.y + gap
        card.width = Math.max(0, g.width - 2 * gap)
        card.height = Math.max(0, g.height - 2 * gap)
    }
    function jump(g, gap) { animate = false; place(g, gap); animate = true }

    onVisibleChanged: {
        if (!visible) return
        Config.refresh()
        const from = outline.visualParentGeometry
        if (from.width > 0 && from.height > 0) {
            jump(from, 0)
            place(outline.geometry, inset)
        } else {
            jump(outline.geometry, inset)
        }
        appear.restart()
    }
    Connections {
        target: outline
        // the window itself moved or resized under a running animation: it would be cut off, so skip it
        function onUnifiedGeometryChanged() { if (window.visible) window.jump(outline.geometry, window.inset) }
    }

    Surface {
        id: card
        radius: Theme.radius
        color: Qt.alpha(Theme.accent, 0.18)
        border { width: 2; color: Qt.alpha(Theme.accent, 0.85) }

        NumberAnimation on opacity { id: appear; from: 0; to: 1; duration: window.duration / 2; easing.type: Easing.OutCubic }
        Behavior on x { enabled: window.animate; NumberAnimation { duration: window.duration; easing.type: Easing.OutExpo } }
        Behavior on y { enabled: window.animate; NumberAnimation { duration: window.duration; easing.type: Easing.OutExpo } }
        Behavior on width { enabled: window.animate; NumberAnimation { duration: window.duration; easing.type: Easing.OutExpo } }
        Behavior on height { enabled: window.animate; NumberAnimation { duration: window.duration; easing.type: Easing.OutExpo } }
    }
}
