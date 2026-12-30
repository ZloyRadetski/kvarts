import Quickshell
import QtQuick
import Kvarts 1.0

// One StatusNotifier item (from Tray.items): left = activate, middle = secondary, right = menu, wheel = scroll.
// From the keyboard: Enter or Space is a left click, the Menu key a right one. A program that asks for attention gets a
// red mark with "!", which is also said aloud.
Item {
    id: root
    required property var item        // SystemTrayItem
    required property var window      // dock window (popup parent)
    property bool tabFocus: true
    width: 30; height: 36
    readonly property string label: item.tooltipTitle || item.title || item.id

    readonly property bool attention: Tray.needsAttention(item)

    Cut { anchors.centerIn: parent; width: 28; height: 28; size: Theme.rCtl; fill: Glass.ink(root.window, ma.pressed ? Style.quiet.press.fill : ma.hovered ? Style.quiet.hover.fill : Style.quiet.fill)
          Glide { on: ma.hovered; radius: Theme.rCtl } }
    Image {
        anchors.centerIn: parent
        width: 18; height: 18
        sourceSize: Qt.size(36, 36)
        smooth: true; mipmap: true
        source: root.item.icon
    }
    Rectangle {    // attention: a sign, not only a colour
        visible: root.attention
        width: Theme.fMicro + 2; height: width; radius: width / 2; color: Theme.red
        anchors { right: parent.right; top: parent.top; rightMargin: 2; topMargin: 4 }
        Text { anchors.centerIn: parent; text: "!"; color: Theme.paper; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.weight: Font.Bold }
    }

    Press { down: ma.pressed; amount: 0.88 }
    HitArea {
        id: ma
        anchors.fill: parent
        tabFocus: root.tabFocus
        name: root.label; description: root.attention ? I18n.tr("Needs attention") : ""
        gap: -2
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        wheels: true
        onClicked: { hint.dismiss(); if (root.item.onlyMenu) menu.toggle(); else Tray.activate(root.item) }
        onMiddleClicked: { hint.dismiss(); Tray.secondaryActivate(root.item) }
        onRightClicked: { hint.dismiss(); menu.toggle() }
        onWheel: w => Tray.scroll(root.item, w.angleDelta.y)
    }

    BarTip {
        id: hint
        item: root; bar: root.window
        hovered: ma.hovered || ma.activeFocus
        title: root.label
        // the protocol allows markup in the description: shown as plain words
        sub: String(root.item.tooltipDescription || "").replace(/<[^>]*>/g, " ").trim()
    }
    ContextMenu {
        id: menu
        item: root; bar: root.window
        handle: root.item.hasMenu ? Tray.menu(root.item) : null
        // an application that offers no menu still answers a right click
        rows: [{ text: I18n.tr("Open"), run: () => Tray.activate(root.item) }]
    }
}
