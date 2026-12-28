import Quickshell
import QtQuick
import Kvarts 1.0

// Battery (only when one exists).
Item {
    id: root
    property var bar: null
    // the width follows the data, never `visible` (see Volume.qml)
    implicitWidth: Power.hasBattery ? batText.implicitWidth + 20 : 0
    implicitHeight: 36
    width: implicitWidth
    height: implicitHeight

    Text {
        id: batText
        visible: Power.hasBattery
        anchors.centerIn: parent
        text: (Power.low ? "! " : "") + Power.percent + "%"     // low: a sign, not only the red
        color: Glass.ink(root.bar, Power.low ? Theme.redBright : Theme.ink)
        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
    }
    function span(sec) {
        const m = Math.round(sec / 60)
        return I18n.tr("{h} h {m} min", { h: Math.floor(m / 60), m: m % 60 })
    }
    HitArea {
        id: ma; anchors.fill: parent; least: 0; gap: -3
        tabFocus: Power.hasBattery
        role: Accessible.StaticText; name: hint.title; description: hint.sub
    }
    BarTip {
        id: hint
        item: root; bar: root.bar; hovered: ma.hovered || ma.activeFocus
        title: I18n.tr("Battery") + ": " + Power.percent + "%"
        sub: Power.low ? I18n.tr("Low battery") + (Power.timeToEmpty > 0 ? " · " + I18n.trc("battery", "Left") + ": " + root.span(Power.timeToEmpty) : "")
           : Power.charging ? (Power.timeToFull > 0 ? I18n.tr("Full in") + " " + root.span(Power.timeToFull) : I18n.tr("Charging"))
           : !Power.onAC && Power.timeToEmpty > 0 ? I18n.trc("battery", "Left") + ": " + root.span(Power.timeToEmpty)
           : Power.onAC ? I18n.tr("Plugged in") : ""
        danger: Power.low
    }
}
