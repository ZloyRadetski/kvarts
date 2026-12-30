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
    property var icons: icon ? [icon] : []   // or several in one button
    property bool filled: false          // on a plate of its own, also when nobody points at it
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
    implicitWidth: !shown ? 0 : vertical ? slot : (text || filled || icons.length > 1 ? row.implicitWidth + (filled ? 36 : 16) : 36)
    implicitHeight: !shown ? 0 : vertical && icons.length > 1 ? row.implicitHeight + 28 : slot

    Cut { id: plate; anchors.fill: parent; anchors.margins: root.slot < 36 ? 2 : 6; size: root.filled ? Theme.radius * Style.button.radius : Theme.rCtl
          readonly property var look: root.filled ? Style.button : Style.quiet
          fill: Glass.ink(root.bar, (ma.pressed ? look.press : ma.hovered || context.open ? look.hover : look).fill)
          line: Glass.ink(root.bar, look.line === undefined ? "transparent" : look.line)
          Glide { on: ma.hovered; radius: plate.size } }
    Grid {
        id: row
        anchors.centerIn: parent; spacing: root.icons.length > 1 ? 10 : 4
        // as many cells as there are things: an empty one would add its gap
        readonly property int cells: Math.max(1, root.icons.length + (root.text !== "" && !root.vertical ? 1 : 0))
        rows: root.vertical ? cells : 1; columns: root.vertical ? 1 : cells
        verticalItemAlignment: Grid.AlignVCenter; horizontalItemAlignment: Grid.AlignHCenter
        Repeater { model: root.icons; Icon { required property string modelData; name: modelData; color: Glass.ink(root.bar, Theme.ink); opacity: root.dim ? 0.5 : 1 } }
        Text { visible: root.text !== "" && !root.vertical; height: Math.ceil(implicitHeight / 2) * 2     // even, or it stands on half a pixel
               text: root.text; color: Glass.ink(root.bar, Theme.ink); font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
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
