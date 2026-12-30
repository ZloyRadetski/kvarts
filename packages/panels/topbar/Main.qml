import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// An example panel package: a thin top bar (no task list — switch windows with Alt+Tab / Meta+N).
// Shows how little a panel needs: it is just a QML window using the shell's services.
PanelWindow {
    id: win
    readonly property string pos: "top"
    property bool menuOpen: false
    anchors { top: true; left: true; right: true }
    implicitHeight: 30
    exclusiveZone: 30
    color: Theme.well
    WlrLayershell.namespace: "kvarts-dock"

    readonly property var activeWin: Windows.windows.find(w => w.id === Windows.active)
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    BarMenu { id: barMenu; anchors.fill: parent; bar: win }
    WlrLayershell.keyboardFocus: barMenu.focusMode
    Row {
        x: 6; height: parent.height; spacing: 10
        Item {
            width: Math.max(72, apps.implicitWidth + 20); height: 22; anchors.verticalCenter: parent.verticalCenter
            Cut { anchors.fill: parent; size: Theme.rTag
                  fill: am.pressed ? Style.quiet.press.fill : am.hovered || Shell.isOpen("launcher") ? Style.quiet.hover.fill : Style.quiet.fill; Glide { on: am.hovered } }
            Text { id: apps; anchors.centerIn: parent; text: I18n.tr("Apps"); color: Theme.inkBright
                   font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.bold: true }
            Press { down: am.pressed }
            HitArea { id: am; anchors.fill: parent; least: 0; gap: -2; name: apps.text; onClicked: Shell.toggle("launcher") }
        }
        Text { anchors.verticalCenter: parent.verticalCenter; text: win.activeWin ? win.activeWin.title : ""
               width: Math.min(implicitWidth, win.width / 3); elide: Text.ElideRight
               color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    }
    Text {
        anchors.centerIn: parent
        text: clock.now.toLocaleString(Qt.locale(I18n.lang), I18n.tr("ddd MMM d  HH:mm"))
        color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fNote
        ClockArea { bar: win; anchors.leftMargin: -10; anchors.rightMargin: -10; anchors.topMargin: -4; anchors.bottomMargin: -4 }
    }
    Row {
        anchors.right: parent.right; anchors.rightMargin: 6; height: parent.height
        AppletHost { name: "privacy"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "tray"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        KbLayout { slot: win.height; implicitWidth: 36; bar: win }
        AppletHost { name: "network"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "bluetooth"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "notifications"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "volume"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "brightness"; slot: win.height; pos: "top"; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
    }
    Clock { id: clock }
}
