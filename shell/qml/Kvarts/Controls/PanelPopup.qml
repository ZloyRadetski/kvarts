import Quickshell
import QtQuick
import Kvarts 1.0

// The menu of an applet: a window beside the panel — a header (title, actions) and a body that scrolls.
// Its size is set when it opens and does not change while it is up: a window that is resized under the pointer
// is stretched by the compositor, and its rows run away. Only one is open at a time; Esc and a click elsewhere close it.
//     PanelPopup { id: menu; item: button; bar: part.bar; title: "Sound"; content: Component { Column { … } } }
//     menu.toggle()
// `content` and `actions` (the buttons at the right of the header) exist only while the menu is up.
// `fit`: the menu is as high as its body needs when it opens, and at least `menuHeight`; `most` keeps a long list from filling the screen.
// A neck ties it to its button on the panel, so that it is seen what was opened.
PopupWindow {
    id: root
    required property Item item          // the menu opens beside it
    property var bar: null               // the panel's `bar`: `pos` = which screen edge it is on
    property string title: ""
    property Component content: null
    property Component actions: null
    property int menuWidth: 420
    property int menuHeight: 420
    property bool fit: false
    property int most: 2000              // `fit` goes no higher than this
    property bool inner: false           // see MenuPane: Esc and the arrow go back first
    signal back()
    property bool open: false
    property double closedAt: 0
    // a click on the icon first takes the grab away (the menu closes) and then arrives: it must not reopen it
    function toggle() { if (open) open = false; else if (Date.now() - closedAt > 200) open = true }
    readonly property string pos: bar && bar.pos ? bar.pos : "bottom"
    readonly property int edge: pos === "top" ? Edges.Bottom : pos === "left" ? Edges.Right : pos === "right" ? Edges.Left : Edges.Top
    readonly property int tallest: (bar && bar.screen ? bar.screen.height : 900) - 140

    readonly property bool upright: pos === "left" || pos === "right"      // the panel stands at a side
    readonly property int gap: 8
    property int tall: menuHeight        // set on opening
    readonly property int paneHeight: Math.min(tallest, tall)

    // how far the menu steps aside so that it does not lie right on the edge of the screen; `spot`: the middle of the
    // button along the menu
    property int aside: 0
    readonly property real spot: (upright ? paneHeight : menuWidth) / 2 + aside
    function away() {
        const win = item ? item.QsWindow.window : null, screen = bar ? bar.screen : null
        if (!win || !screen) return 0
        const at = item.mapToItem(null, item.width / 2, item.height / 2), full = upright ? screen.height : screen.width
        const size = upright ? win.height : win.width, a = win.anchors || {}, m = win.margins || {}
        // where the panel begins on the screen: the compositor puts it in the middle, unless it holds on to one end
        const near = upright ? a.top : a.left, far = upright ? a.bottom : a.right
        const from = near && !far ? (upright ? m.top : m.left) || 0 : far && !near ? full - size - ((upright ? m.bottom : m.right) || 0) : (full - size) / 2
        const mid = from + (upright ? at.y : at.x), half = (upright ? paneHeight : menuWidth) / 2 + Theme.s2
        return Math.round(mid + half > full ? mid + half - full : mid < half ? mid - half : 0)
    }

    property bool prepared: false        // the body is there before the window, to be measured
    visible: false
    onOpenChanged: { if (open) { prepared = true; tall = fit ? Math.max(menuHeight, Math.min(most, pane.wanted())) : menuHeight; aside = away(); Popups.take(root); visible = true } else closedAt = Date.now() }
    onVisibleChanged: {
        if (!visible) { open = false; prepared = false }
        // an autohiding panel stays out while its menu is up
        if (bar && bar.menuOpen !== undefined) bar.menuOpen = visible
    }
    anchor.item: item
    anchor.edges: edge
    anchor.gravity: edge
    // up to the button itself; the pane keeps the gap, the neck fills it
    anchor.margins.top: upright ? -2 * Math.max(0, aside) : 0; anchor.margins.bottom: upright ? 2 * Math.min(0, aside) : 0
    anchor.margins.left: upright ? 0 : -2 * Math.max(0, aside); anchor.margins.right: upright ? 0 : 2 * Math.min(0, aside)
    implicitWidth: menuWidth + (upright ? gap : 0)
    implicitHeight: paneHeight + (upright ? 0 : gap)
    color: "transparent"
    grabFocus: true

    Connections { target: fx; function onActiveChanged() { if (!fx.active && !root.open) root.visible = false } }
    Fx { id: fx; target: whole; shown: root.open; event: "popup"; edge: root.pos
         originX: root.upright ? -1 : root.spot; originY: root.upright ? root.spot : -1 }
    Item {
        id: whole
        width: root.implicitWidth; height: root.implicitHeight
        MenuPane {
            id: pane
            x: root.pos === "left" ? root.gap : 0; y: root.pos === "top" ? root.gap : 0
            width: root.menuWidth; height: root.paneHeight
            focus: true
            Keys.onEscapePressed: if (root.inner) root.back(); else root.open = false
            inner: root.inner; onBack: root.back()
            title: root.title
            content: root.content
            actions: root.actions
            live: root.visible || root.prepared
        }
        MenuNeck {
            pane: pane; edge: root.pos; gap: root.gap; middle: root.spot
            wide: root.item ? root.upright ? root.item.height : root.item.width : 0
        }
    }
}
