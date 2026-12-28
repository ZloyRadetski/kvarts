import QtQuick
import Kvarts 1.0

// Current keyboard layout (RU / US …); click cycles layouts, right click picks one. Comes from the `Keyboard` API.
Item {
    id: root
    property int slot: 48
    property var bar: null             // the panel's `bar`, for the side the hint and menu open on
    property bool vertical: false      // on a vertical bar the chip is as wide as the bar is thick
    // nothing to show (no layout known yet): zero length, so the bar leaves no gap
    implicitWidth: vertical ? slot : label.implicitWidth + 20
    implicitHeight: code === "" ? 0 : slot
    visible: code !== ""
    readonly property string code: Keyboard.code
    Cut { anchors.fill: parent; anchors.margins: root.slot < 36 ? 2 : 6; size: Theme.rCtl; fill: Glass.ink(root.bar, ma.pressed ? Style.quiet.press.fill : ma.hovered || menu.open ? Style.quiet.hover.fill : Style.quiet.fill) }
    Text { id: label; anchors.centerIn: parent; text: root.code; color: Glass.ink(root.bar, Theme.ink)
           font.family: Theme.fontMono; font.pixelSize: Theme.fBody }
    HitArea {
        id: ma; anchors.fill: parent; least: 0; gap: -5
        name: hint.title; description: hint.sub
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: { hint.dismiss(); Keyboard.next() }
        onRightClicked: { hint.dismiss(); menu.toggle() }
    }
    function name(l) { return l ? l.name || l.short : "" }
    BarTip { id: hint; item: root; bar: root.bar; hovered: ma.hovered || ma.activeFocus
             title: root.name(Keyboard.layouts[Keyboard.current]); sub: I18n.tr("Click to switch the layout") }
    ContextMenu {
        id: menu
        item: root; bar: root.bar
        rows: Keyboard.layouts.map((l, i) => ({ text: root.name(l), current: i === Keyboard.current, run: () => Keyboard.set(i) }))
            .concat([{ sep: true }, { text: I18n.tr("Keyboard settings…"), run: () => Shell.openSettings("keyboard") }])
    }
}
