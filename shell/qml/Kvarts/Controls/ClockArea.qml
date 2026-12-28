import QtQuick
import Kvarts 1.0

// What makes a panel's clock respond: put it inside the clock. Click = calendar, right click = menu,
// hover = the full date.
//     ClockArea { bar: win }
Item {
    id: root
    property var bar: null
    anchors.fill: parent
    property date now: new Date()

    Cut { z: -1; anchors.fill: parent; anchors.margins: 3; size: Theme.rCtl
                fill: Glass.ink(root.bar, hit.pressed ? Style.quiet.press.fill : hit.hovered || calendar.open ? Style.quiet.hover.fill : Style.quiet.fill) }
    BarTip {
        id: tip
        item: root; bar: root.bar
        hovered: (hit.hovered || hit.activeFocus) && !calendar.open
        title: root.now.toLocaleDateString(Qt.locale(I18n.lang), Locale.LongFormat)
        sub: I18n.tr("Click for the calendar")
    }
    HitArea {
        id: hit; anchors.fill: parent; least: 0; gap: -3
        name: root.now.toLocaleDateString(Qt.locale(I18n.lang), Locale.LongFormat); description: tip.sub
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: { tip.dismiss(); calendar.toggle() }
        onRightClicked: { tip.dismiss(); menu.toggle() }
        onHoveredChanged: if (hovered) root.now = new Date()
        onActiveFocusChanged: if (activeFocus) root.now = new Date()
    }
    CalendarPopup { id: calendar; item: root; bar: root.bar }
    ContextMenu {
        id: menu
        item: root; bar: root.bar
        rows: [
            { text: I18n.tr("Calendar"), run: () => { menu.visible = false; calendar.toggle() } },
            { sep: true },
            { text: I18n.tr("Clock settings…"), run: () => Shell.openSettings("general") },
            { text: I18n.tr("Language & region…"), run: () => Shell.openSettings("locale") }
        ]
    }
}
