import QtQuick
import Kvarts 1.0

// The hint of a thing inside a window: what it does and, when there is one, its keys. It opens after a pause under the
// pointer or as soon as the thing has the keyboard, takes no input, and stays inside the window. TextButton, GlyphButton
// and Segmented have one of their own (`tip`, `shortcut`); on a panel use BarTip, which is a window.
//     Tip { item: row; text: I18n.tr("Free space"); shortcut: "F5"; hovered: ma.containsMouse }
// A press on the thing is an answer already: call dismiss().
Item {
    id: root
    property Item item: parent
    property string text: ""             // empty: no hint
    property string shortcut: ""
    property bool hovered: false
    property int delay: 450
    property var card: null
    property Item leaving: null          // dismissed and fading out
    readonly property bool wanted: text !== "" && hovered && !!item && item.visible
    visible: false
    onWantedChanged: if (wanted) wait.restart(); else dismiss()
    // a hint cannot outlive its thing: what it does by itself stops with the thing, and it would stay on the window
    Component.onDestruction: { if (card) card.destroy(); if (leaving) leaving.destroy() }
    Timer { id: wait; interval: root.delay; onTriggered: root.show() }

    function dismiss() {
        wait.stop()
        if (card) { card.up = false; leaving = card }
        card = null
    }
    function show() {
        const over = root.item && root.item.Window.window ? root.item.Window.window.contentItem : null
        if (!over || card || !wanted) return
        const c = made.createObject(over, { text: root.text, shortcut: root.shortcut })
        const at = root.item.mapToItem(over, 0, 0)
        const below = at.y + root.item.height + 6
        c.over = below + c.height > over.height - 4
        c.x = Math.round(Math.max(4, Math.min(over.width - c.width - 4, at.x + (root.item.width - c.width) / 2)))
        c.y = Math.round(c.over ? at.y - c.height - 6 : below)
        card = c
        c.up = true
    }
    // the words may change while the hint is seen (a switch says what the next press does)
    onTextChanged: if (card) card.text = text

    Component {
        id: made
        Surface {
            id: pane
            property string text: ""
            property string shortcut: ""
            property bool over: false
            property bool up: false
            z: 1000
            enabled: false
            material: "tip"
            width: Math.min(360, words.implicitWidth + 20); height: words.implicitHeight + 12
            onUpChanged: if (!up) Qt.callLater(pane.leave)
            function leave() { if (!fx.active) pane.destroy() }
            Fx { id: fx; target: pane; shown: pane.up; event: "tooltip"; edge: pane.over ? "bottom" : "top"; onActiveChanged: if (!active && !pane.up) pane.destroy() }
            Row {
                id: words
                anchors.centerIn: parent; spacing: 10
                Text { text: pane.text; textFormat: Text.PlainText; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                       width: Math.min(implicitWidth, 320); wrapMode: Text.Wrap }
                Text { visible: text !== ""; anchors.verticalCenter: parent.verticalCenter; text: pane.shortcut; color: Theme.dim
                       font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
            }
        }
    }
}
