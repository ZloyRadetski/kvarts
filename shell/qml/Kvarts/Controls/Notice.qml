import QtQuick
import Kvarts 1.0

// What was just done, said at the bottom of a window, with one thing to do about it. It goes by itself; the line along
// its edge is the time that is left, and the pointer stops it. For a thing that has already happened: a question is a Modal.
//     Notice { id: notice; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 40 }
//              onActed: host.undo() }
//     notice.say(I18n.trn("%1 file moved", "%1 files moved", n).arg(n), I18n.tr("Undo"), "Ctrl+Z")
// The newest message takes the place of the one before.
Surface {
    id: root
    property string text: ""
    property string action: ""           // empty: only the words
    property string shortcut: ""
    property bool open: false
    property int stay: 8000              // own: time to read, not the speed of a movement
    property real rest: 1                // 1 … 0
    signal acted()

    function say(words, act, keys) {
        text = words; action = act || ""; shortcut = keys || ""
        open = true
        count.restart()
    }
    function dismiss() { open = false; count.stop() }

    visible: fx.active
    enabled: open
    z: 70
    radius: Theme.rTile
    color: Theme.sheet
    width: Math.min(parent ? parent.width - 32 : 480, line.implicitWidth + 24); height: 44
    Accessible.role: Accessible.AlertMessage
    Accessible.name: text

    HoverHandler { id: over }
    NumberAnimation { id: count; target: root; property: "rest"; from: 1; to: 0; duration: root.stay; onFinished: root.open = false }
    readonly property bool held: over.hovered || button.activeFocus
    onHeldChanged: if (count.running) held ? count.pause() : count.resume()

    Fx { id: fx; target: root; shown: root.open; event: "notification"; edge: "bottom" }
    MouseArea { anchors.fill: parent }
    Row {
        id: line
        anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
        spacing: Theme.s2
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, root.parent ? root.parent.width - 48 - (button.visible ? button.width + 8 : 0) - close.width - 8 : implicitWidth)
            elide: Text.ElideMiddle; text: root.text; textFormat: Text.PlainText; color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        }
        TextButton { id: button; visible: root.action !== ""; asWritten: true; text: root.action; tip: root.shortcut !== "" ? root.action : ""; shortcut: root.shortcut
                     onClicked: { root.dismiss(); root.acted() } }
        GlyphButton { id: close; quiet: true; icon: "window-close"; tip: I18n.tr("Close"); onClicked: root.dismiss() }
    }
    Rectangle { x: root.radius; y: parent.height - 2; height: 1; width: (parent.width - 2 * x) * root.rest; color: Theme.dim }
}
