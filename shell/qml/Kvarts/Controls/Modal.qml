import QtQuick
import Kvarts 1.0

// A question inside a window: the window dims, a card (Surface) stands in the middle: a header of tracked capitals,
// the body, and the buttons at the bottom right. Whatever is put inside goes to the body; a click outside asks
// to close. The owner sets `open` (what is drawn is what the owner says).
// `safe`: the button that has the keyboard when the question opens, so that Enter does no harm; give it to the one that
// changes nothing (Cancel) wherever the other one loses something. Unset, the card itself has the keyboard.
//
//   Modal {
//       anchors.fill: parent
//       open: asking; title: I18n.tr("Delete"); onDismissed: asking = false
//       Text { width: parent.width; wrapMode: Text.Wrap; text: "Delete 3 items?"; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
//       safe: cancel
//       buttons: [
//           TextButton { id: cancel; text: I18n.tr("Cancel"); onClicked: asking = false },
//           TextButton { text: I18n.tr("Delete"); on: true; onClicked: remove() }
//       ]
//   }
Item {
    id: root
    property bool open: false
    property string title: ""
    property int cardWidth: 400
    property Item safe: null
    default property alias body: bodyBox.data
    property alias buttons: btnRow.data
    signal dismissed()

    visible: open
    z: 50
    Keys.onEscapePressed: root.dismissed()
    // the keyboard comes into the card and stays in it; the owner may give it to a field afterwards
    property Item before: null
    onOpenChanged: {
        const w = root.Window.window
        if (open) { before = w ? w.activeFocusItem : null; card.forceActiveFocus(); if (safe) safe.forceActiveFocus(Qt.TabFocusReason) }
        else if (before) { if (card.activeFocus || safe && inside(w ? w.activeFocusItem : null)) before.forceActiveFocus(); before = null }
    }

    // made already open (a Loader): no change of `open` to hear
    Component.onCompleted: if (open && safe) safe.forceActiveFocus(Qt.TabFocusReason)
    function inside(i) { for (let p = i; p; p = p.parent) if (p === card) return true; return false }

    Rectangle { anchors.fill: parent; color: Style.shade.fill }
    MouseArea { anchors.fill: parent; onClicked: root.dismissed(); onWheel: w => w.accepted = true }

    Surface {
        id: card
        material: "window"
        Accessible.role: Accessible.Dialog
        Accessible.name: root.title
        function turn(forward) {
            let at = root.Window.window ? root.Window.window.activeFocusItem : null
            for (let n = 0; at && n < 200; n++) { at = at.nextItemInFocusChain(forward); if (at !== card && root.inside(at)) { at.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason); return } }
        }
        Keys.onTabPressed: turn(true)
        Keys.onBacktabPressed: turn(false)
        anchors.centerIn: parent
        width: Math.min(root.cardWidth, root.width - 32)
        height: col.implicitHeight
        MouseArea { anchors.fill: parent }
        Column {
            id: col
            width: parent.width
            Item {
                visible: root.title !== ""
                width: parent.width; height: visible ? Theme.headH : 0
                Text {
                    x: 16; width: parent.width - 32; anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight; text: root.title; color: Theme.inkBright
                    font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            }
            Item {
                width: parent.width; height: bodyBox.implicitHeight + 28
                Column { id: bodyBox; x: 16; y: 14; width: parent.width - 32; spacing: 10 }
            }
            Item {
                visible: btnRow.children.length > 0
                width: parent.width; height: visible ? Theme.ctlH + 16 : 0
                Row { id: btnRow; anchors.right: parent.right; anchors.rightMargin: 16; anchors.top: parent.top; spacing: 6 }
            }
        }
    }
}
