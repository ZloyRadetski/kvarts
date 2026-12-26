import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Add "awake" to the panel's layout: a switch that holds back screen off and sleep (`Session.stayAwake`)
AppletButton {
    readonly property string on: Session.stayAwake
    icon: on ? "system-suspend-inhibited-symbolic" : "system-suspend-uninhibited-symbolic"
    dim: !on
    tip: on === "screen" ? I18n.tr("The screen stays on") : on ? I18n.tr("The computer stays awake") : I18n.tr("Keep awake")
    tipSub: on ? I18n.tr("Click to allow sleep again") : ""
    contextRows: [{ text: I18n.tr("Keep the screen on"), current: on === "screen", run: () => Session.setStayAwake("screen") },
                  { text: I18n.tr("Only keep from sleeping"), current: on === "sleep", run: () => Session.setStayAwake("sleep") },
                  { text: I18n.tr("Allow sleep"), current: !on, run: () => Session.setStayAwake("") },
                  { sep: true },
                  { text: I18n.tr("Power settings…"), run: () => Shell.openSettings("power") }]
    onClicked: Session.setStayAwake(on ? "" : "screen")
}
