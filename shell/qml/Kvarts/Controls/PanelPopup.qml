import Quickshell
import QtQuick
import Kvarts 1.0

// The menu of an applet: a window beside the panel — a header (title, actions) and a body that scrolls.
// Its size is set when it opens and does not change while it is up: a window that is resized under the pointer
// is stretched by the compositor, and its rows run away. Only one is open at a time; Esc and a click elsewhere close it.
//     PanelPopup { id: menu; item: button; bar: part.bar; title: "Sound"; content: Component { Column { … } } }
//     menu.toggle()
// `content` and `actions` (the buttons at the right of the header) exist only while the menu is up.
PopupWindow {
    id: root
    required property Item item          // the menu opens beside it
    property var bar: null               // the panel's `bar`: `pos` = which screen edge it is on
    property string title: ""
    property Component content: null
    property Component actions: null
    property int menuWidth: 420
    property int menuHeight: 420
    property bool inner: false           // see MenuPane: Esc and the arrow go back first
    signal back()
    property bool open: false
    property double closedAt: 0
    // a click on the icon first takes the grab away (the menu closes) and then arrives: it must not reopen it
    function toggle() { if (open) open = false; else if (Date.now() - closedAt > 200) open = true }
    readonly property string pos: bar && bar.pos ? bar.pos : "bottom"
    readonly property int edge: pos === "top" ? Edges.Bottom : pos === "left" ? Edges.Right : pos === "right" ? Edges.Left : Edges.Top
    readonly property int tallest: (bar && bar.screen ? bar.screen.height : 900) - 140

    // how far the menu steps aside so that it does not lie right on the edge of the screen (a bar as wide as the screen)
    property int aside: 0
    function away() {
        const win = item ? item.QsWindow.window : null
        if (!win || !bar || !bar.screen || pos === "left" || pos === "right" || win.width !== bar.screen.width) return 0
        const mid = item.mapToItem(null, item.width / 2, 0).x, half = menuWidth / 2 + Theme.s2
        return Math.round(mid + half > win.width ? mid + half - win.width : mid < half ? mid - half : 0)
    }

    visible: false
    onOpenChanged: { if (open) { aside = away(); Popups.take(root); visible = true } else closedAt = Date.now() }
    onVisibleChanged: {
        if (!visible) open = false
        // an autohiding panel stays out while its menu is up
        if (bar && bar.menuOpen !== undefined) bar.menuOpen = visible
    }
    anchor.item: item
    anchor.edges: edge
    anchor.gravity: edge
    anchor.margins.top: -8; anchor.margins.bottom: -8; anchor.margins.left: -8 - 2 * Math.max(0, aside); anchor.margins.right: -8 + 2 * Math.min(0, aside)
    implicitWidth: menuWidth
    implicitHeight: Math.min(tallest, menuHeight)
    color: "transparent"
    grabFocus: true

    Connections { target: fx; function onActiveChanged() { if (!fx.active && !root.open) root.visible = false } }
    Fx { id: fx; target: pane; shown: root.open; event: "popup"; edge: root.pos }
    MenuPane {
        id: pane
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: if (root.inner) root.back(); else root.open = false
        inner: root.inner; onBack: root.back()
        title: root.title
        content: root.content
        actions: root.actions
        live: root.visible
    }
}
