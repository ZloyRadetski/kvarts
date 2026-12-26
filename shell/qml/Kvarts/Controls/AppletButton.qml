import QtQuick
import Kvarts 1.0

// The icon of an applet on a panel: a symbolic icon in the theme's colour, optionally a short text beside it.
// Set `shown: false` when there is nothing to show: the panel then gives the place to others.
// Tab reaches it where the window takes the keyboard (`tabFocus: false` keeps it out): Enter and Space click it, the Menu
// key opens its menu. Screen readers hear `tip` (or `text`) and `tipSub`.
Item {
    id: root
    property var bar: null               // the panel's `bar` (slot = thickness, vertical)
    property string icon: ""             // freedesktop icon name
    property string text: ""
    property bool dim: false
    property bool shown: true
    property string tip: ""             // hint on hover: a name,
    property string tipSub: ""          // and a quieter line under it
    property var contextRows: []        // right-click menu: ContextMenu rows
    property bool tabFocus: true
    signal clicked()
    signal middleClicked()
    signal wheel(int steps)

    readonly property bool vertical: bar ? bar.vertical === true : false
    readonly property int slot: bar && bar.slot ? bar.slot : 40
    // sizes follow `shown`, never `visible`: a hidden part's child reads "not visible" and would stay hidden
    visible: shown
    implicitWidth: !shown ? 0 : vertical ? slot : (text ? row.implicitWidth + 16 : 36)
    implicitHeight: shown ? slot : 0

    Cut { anchors.fill: parent; anchors.margins: root.slot < 36 ? 2 : 6; size: Theme.rCtl; fill: ma.pressed ? Theme.plate : ma.hovered || context.open ? Theme.raised : "transparent" }
    Row {
        id: row
        anchors.centerIn: parent; spacing: 4
        Icon { name: root.icon; opacity: root.dim ? 0.5 : 1; anchors.verticalCenter: parent.verticalCenter }
        Text { visible: root.text !== "" && !root.vertical; anchors.verticalCenter: parent.verticalCenter; text: root.text; color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
    }
    property int turned: 0
    Press { down: ma.pressed; amount: 0.88 }
    HitArea {
        id: ma; anchors.fill: parent
        tabFocus: root.tabFocus
        name: root.tip || root.text; description: root.tipSub
        // the brackets go round the plate, inside the panel
        gap: root.slot < 36 ? -2 : -5
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        wheels: true
        onClicked: { hint.dismiss(); root.clicked() }
        onMiddleClicked: { hint.dismiss(); root.middleClicked() }
        onRightClicked: { hint.dismiss(); if (root.contextRows.length) context.toggle() }
        // a touchpad sends many small turns: one step per notch (120)
        onWheel: w => {
            root.turned += w.angleDelta.y
            const steps = Math.trunc(root.turned / 120)
            if (steps) { root.turned -= steps * 120; root.wheel(steps) }
        }
    }
    BarTip { id: hint; item: root; bar: root.bar; title: root.tip; sub: root.tipSub; hovered: ma.hovered || ma.activeFocus }
    ContextMenu { id: context; item: root; bar: root.bar; rows: root.contextRows }
}
