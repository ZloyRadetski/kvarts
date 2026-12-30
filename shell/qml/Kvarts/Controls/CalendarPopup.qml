import QtQuick
import Kvarts 1.0

// The calendar beside the panel, see CalendarMenu.
PanelPopup {
    menuWidth: 440
    menuHeight: 320; fit: true
    content: Component { CalendarMenu {} }
}
