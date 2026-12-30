import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A panel part: add "proxy" to the panel's layout (Settings → Taskbar → Layout), e.g. "menu,|,tasks,spacer,proxy,tray,clock".
// Shows whether the system proxy is on (kvarts-netd does the work; this only reads `Network.proxy`):
//   bright icon = in force, dim = off, red dot = the last check failed.
//   click = switch on/off (with nothing set up it opens Settings → Proxy), middle click = check now, right click = menu.
// The panel gives the part a `bar` property (slot = bar thickness, vertical, pos).
Item {
    id: part
    property var bar
    readonly property bool vertical: bar ? bar.vertical : false
    readonly property int slot: bar ? bar.slot : 48
    readonly property var px: Network.proxy
    readonly property bool failed: px.enabled && px.lastCheck !== null && !px.lastCheck.ok
    // shown when something is set up (or the option says always)
    readonly property bool shown: px.enabled || px.configured || Config.get("panel-parts.proxy.always", true)

    visible: shown
    implicitWidth: shown ? (vertical ? slot : 36) : 0
    implicitHeight: shown ? (vertical ? 36 : slot) : 0

    Cut { anchors.fill: parent; anchors.margins: 6; size: Theme.rCtl; fill: Glass.ink(part.bar, ma.pressed ? Style.quiet.press.fill : ma.hovered || menu.open ? Style.quiet.hover.fill : Style.quiet.fill); Glide { on: ma.hovered } }
    Item {
        anchors.centerIn: parent; width: 18; height: 18
        opacity: part.px.enabled ? 1 : 0.4
        // a globe, drawn here: icon themes differ and a dark one vanishes on a dark panel
        Canvas {
            id: globe
            anchors.fill: parent
            readonly property color ink: Glass.ink(part.bar, Theme.inkBright)
            onInkChanged: requestPaint()
            onPaint: {
                const c = getContext("2d")
                c.reset()
                c.strokeStyle = ink; c.lineWidth = 1.5
                const r = width / 2 - 1.5, cx = width / 2, cy = height / 2
                c.beginPath(); c.arc(cx, cy, r, 0, 2 * Math.PI); c.stroke()
                c.beginPath(); c.moveTo(cx - r, cy); c.lineTo(cx + r, cy); c.stroke()
                c.beginPath(); c.ellipse(cx - r * 0.45, cy - r, r * 0.9, 2 * r); c.stroke()
            }
        }
    }
    // a failed check
    Rectangle {
        visible: part.failed
        width: 7; height: 7; radius: 3.5; color: Glass.ink(part.bar, Theme.redBright)     // own: a state dot is round
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 9
    }

    HitArea {
        id: ma; anchors.fill: parent; least: 0; gap: -5
        name: part.line1; description: part.line2
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        onClicked: { hint.dismiss(); part.px.setEnabled(!part.px.enabled) }
        onMiddleClicked: { hint.dismiss(); part.px.check() }
        onRightClicked: { hint.dismiss(); menu.toggle() }
    }

    // the hint: state, server, last check
    readonly property string line1: px.enabled
        ? (px.mode === "pac" ? I18n.tr("Proxy script") : I18n.tr("Proxy on")) + (px.summary ? ": " + px.summary : "")
        : (px.configured ? I18n.tr("Proxy off") : I18n.tr("Proxy not set up"))
    readonly property string line2: !px.enabled || px.lastCheck === null ? ""
        : px.lastCheck.ok ? I18n.tr("Last check: works") + (px.lastCheck.ip ? " (" + px.lastCheck.ip + ")" : "")
        : I18n.tr("Last check failed") + ": " + px.lastCheck.error
    BarTip { id: hint; item: part; bar: part.bar; hovered: ma.hovered || ma.activeFocus; title: part.line1; sub: part.line2; danger: part.failed }
    ContextMenu {
        id: menu
        item: part; bar: part.bar
        rows: [{ text: part.px.enabled ? I18n.tr("Turn the proxy off") : I18n.tr("Turn the proxy on"), run: () => part.px.setEnabled(!part.px.enabled) },
               { text: I18n.tr("Check now"), run: () => part.px.check() },
               { sep: true },
               { text: I18n.tr("Proxy settings…"), run: () => Shell.openSettings("proxy") }]
    }
}
