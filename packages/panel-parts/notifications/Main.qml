import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The notification history applet: the bell; its menu is Popup.qml
Item {
    id: part
    property var bar
    function opt(key, fallback) { return Config.get("panel-parts.notifications." + key, fallback) }
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        icon: Notifications.dnd ? "notifications-disabled-symbolic" : "notifications-symbolic"
        dim: Notifications.dnd
        text: part.opt("count", true) && Notifications.unseen > 0 && !menu.open ? String(Notifications.unseen) : ""
        tip: Notifications.dnd ? I18n.tr("Do not disturb") : I18n.tr("Notifications")
        tipSub: Notifications.unseen > 0 ? I18n.tr("Not looked at: {n}", { n: Notifications.unseen }) : ""
        contextRows: [{ text: I18n.tr("Do not disturb"), current: Notifications.dnd, run: () => Notifications.setDnd(!Notifications.dnd) },
                      // the menu that opens offers to take it back
                      { text: I18n.tr("Clear the history"), run: () => { Notifications.clearHistory(); menu.open = true } },
                      { sep: true },
                      { text: I18n.tr("Notification settings"), run: () => Shell.openSettings("notifications") }]
        onClicked: menu.toggle()
        onMiddleClicked: Notifications.setDnd(!Notifications.dnd)
    }
    // what arrives while the menu is up is seen too
    Connections { target: Notifications; function onUnseenChanged() { if (menu.open && Notifications.unseen > 0) Notifications.markSeen() } }
    PanelPopup {
        id: menu
        item: part
        bar: part.bar
        menuWidth: part.opt("width", 420)
        menuHeight: 420; fit: true; most: 760
        title: I18n.tr("Notifications")
        actions: Component { AppletButton { bar: ({ slot: 30, vertical: false }); icon: "preferences-system-symbolic"; onClicked: { menu.open = false; Shell.openSettings("notifications") } } }
        content: Component { Popup {} }
        onOpenChanged: if (open && Notifications.unseen > 0) Notifications.markSeen()
    }
}
