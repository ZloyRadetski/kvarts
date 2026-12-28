import QtQuick
import Kvarts 1.0

// What goes on past an edge of a list melts away there instead of being cut (`fade` of [part.scroll], in pixels; 0: cut).
// Only the alpha of the content changes, so glass under it stays as it is. It lies beside the Flickable, like ScrollMark:
//     Flickable { id: flick; clip: true }   ScrollFade { id: fade; of: flick }
// `fade.reveal(y, height)` is where to scroll so that what has the keyboard is whole and clear of the fade.
// Nothing is drawn aside while nothing is hidden. The software renderer cannot do it: there the list is cut as before.
Item {
    id: root
    required property Flickable of
    property bool scrolls: true         // false: what is hidden now is not there to be scrolled to (a list still unfolding)
    property real size: Style.scroll.fade
    // how deep the fade is at each edge: as deep as what is hidden past it, up to `size`, so that it never jumps
    readonly property real above: depth(of.contentY - of.originY + of.topMargin)
    readonly property real below: depth(of.originY + of.contentHeight + of.bottomMargin - of.contentY - of.height)
    readonly property bool able: size > 0 && GraphicsInfo.api !== GraphicsInfo.Software && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool on: able && scrolls && (above >= 0.5 || below >= 0.5)
    function depth(hidden) { return Math.max(0, Math.min(size, hidden)) }
    function reveal(y, height, room) {
        const clear = Math.max(room || 0, able ? size : 0)
        const to = Math.min(y - clear, Math.max(of.contentY, y + height + clear - of.height))
        return Math.max(of.originY, Math.min(to, of.originY + of.contentHeight - of.height))
    }

    Component {
        id: melt
        ShaderEffect {
            property var source
            property real tall: height
            property real above: root.above
            property real below: root.below
            fragmentShader: "scrollfade.frag.qsb"
        }
    }
    // the effect first: the layer is never drawn without it
    Binding { target: root.of; property: "layer.effect"; value: melt; when: root.on }
    Binding { target: root.of; property: "layer.enabled"; value: true; when: root.on }
}
