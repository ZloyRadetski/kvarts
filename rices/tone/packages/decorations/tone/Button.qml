import QtQuick
import org.kde.kwin.decoration

// A sign alone; its round plate comes with the pointer. The common signs are drawn, so that no font has to have them
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ pin: "●", above: "▲", below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    readonly property bool closing: kind === "close" && (hovered || pressed)
    readonly property var part: pal.style ? pal.style.button : null
    readonly property color ink: closing ? "white" : pal.fg
    width: pal.buttonSize; height: pal.buttonSize
    opacity: b.enabled ? 1 : 0.4
    Rectangle {
        id: plate
        anchors.fill: parent; anchors.margins: 2; radius: width / 2
        color: b.closing ? pal.red : !b.part ? (b.hovered ? pal.hover : "transparent")
             : b.pressed ? b.part.press.fill : b.hovered || b.toggled ? b.part.hover.fill : "transparent"
        Behavior on color { ColorAnimation { duration: 120 } }
    }
    Item {
        anchors.centerIn: parent; width: 10; height: 10
        // minimize
        Rectangle { visible: b.kind === "minimize"; y: 4.25; width: 10; height: 1.5; radius: 0.75; color: b.ink; antialiasing: true }
        // close
        Repeater {
            model: b.kind === "close" ? [45, -45] : []
            Rectangle { required property var modelData; anchors.centerIn: parent; width: 12; height: 1.5; radius: 0.75; rotation: modelData; color: b.ink; antialiasing: true }
        }
        // maximize: a round frame, a smaller one when the window is large
        Rectangle {
            visible: b.kind === "maximize"
            anchors.centerIn: parent; width: pal.max ? 7 : 10; height: width; radius: 3
            color: "transparent"; border.width: 1.5; border.color: b.ink; antialiasing: true
        }
    }
    Text { anchors.centerIn: parent; visible: b.glyph !== ""; text: b.glyph; color: b.ink; font.pixelSize: Math.round(pal.buttonSize * 0.5) }
}
