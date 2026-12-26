import Quickshell
import QtQuick
import Kvarts 1.0

// The hint of a thing on a panel: a name and, under it, one quieter line or two. It opens after a pause beside
// the panel and takes no input. Tell it when the pointer is on the thing, and dismiss it on a click:
//     BarTip { id: tip; item: button; bar: part.bar; title: "Sound"; sub: "40 %"; hovered: ma.containsMouse }
PopupWindow {
    id: root
    required property Item item          // the hint opens beside it
    property var bar: null               // the panel's `bar`: `pos` = which screen edge it is on
    property string title: ""            // empty: no hint
    property string sub: ""
    property bool danger: false          // the second line is about a failure
    property bool hovered: false
    property int delay: 450

    property bool open: false
    function dismiss() { openT.stop(); open = false }
    // focus moved to another window: the hint goes, even if the panel never heard the pointer leave
    Connections { target: Windows; function onActiveChanged() { root.dismiss() } }
    onHoveredChanged: if (hovered) openT.restart(); else dismiss()
    Timer { id: openT; interval: root.delay
            onTriggered: if (root.hovered && root.title !== "" && !(root.bar && root.bar.menuOpen)) root.open = true }
    onOpenChanged: if (open) visible = true

    readonly property string pos: bar && bar.pos ? bar.pos : "bottom"
    readonly property int edge: pos === "top" ? Edges.Bottom : pos === "left" ? Edges.Right : pos === "right" ? Edges.Left : Edges.Top
    visible: false
    anchor.item: item
    anchor.edges: edge
    anchor.gravity: edge
    anchor.margins.top: -8; anchor.margins.bottom: -8; anchor.margins.left: -8; anchor.margins.right: -8
    // the window keeps one size: its text changes while it is up (the volume under the wheel), and a window resized on
    // the screen is stretched by the compositor. The card is at its side that faces the panel
    readonly property bool side: pos === "left" || pos === "right"
    implicitWidth: 348; implicitHeight: 120
    color: "transparent"
    mask: Region {}

    TextMetrics { id: m1; font: l1.font; text: root.title }
    TextMetrics { id: m2; font: l2.font; text: root.sub }
    Connections { target: fx; function onActiveChanged() { if (!fx.active && !root.open) root.visible = false } }
    Fx { id: fx; target: pane; shown: root.open; event: "tooltip"; edge: root.pos }
    Surface {
        id: pane
        radius: Theme.rCtl
        // measured apart: a Text's own width depends on the width we give it
        width: Math.min(320, Math.ceil(Math.max(m1.advanceWidth, m2.advanceWidth)) + 2) + 28
        height: col.implicitHeight + 16
        x: root.pos === "left" ? 0 : root.pos === "right" ? parent.width - width : Math.round((parent.width - width) / 2)
        y: root.pos === "top" ? 0 : root.side ? Math.round((parent.height - height) / 2) : parent.height - height
        Column {
            id: col
            x: 14; y: 8; width: parent.width - 28; spacing: 2
            Text { id: l1; width: parent.width; text: root.title; elide: Text.ElideRight
                   color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
            Text { id: l2; width: parent.width; visible: text !== ""; text: root.sub
                   wrapMode: Text.WordWrap; maximumLineCount: 3; elide: Text.ElideRight
                   color: root.danger ? Theme.redBright : Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
        }
    }
}
