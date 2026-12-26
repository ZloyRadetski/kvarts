import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Add "power" to the panel's layout: a button that opens the power menu (the `session-menu` slot)
AppletButton {
    icon: "system-shutdown-symbolic"
    tip: I18n.tr("Power")
    contextRows: [{ text: I18n.tr("Lock"), run: () => Session.lock() },
           { text: I18n.tr("Sleep"), run: () => Session.suspend() },
           { sep: true },
           { text: I18n.tr("Power menu"), run: () => Shell.toggle("session_menu") }]
    onClicked: Shell.toggle("session_menu")
}
