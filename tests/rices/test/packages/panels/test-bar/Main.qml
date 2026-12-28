import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

PanelWindow {
    anchors { bottom: true; left: true; right: true }
    implicitHeight: Theme.ctlH
    exclusiveZone: implicitHeight
    color: Theme.accent
    WlrLayershell.namespace: "kvarts-dock"
    Text { anchors.centerIn: parent; text: "test rice"; color: Theme.well; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
}
