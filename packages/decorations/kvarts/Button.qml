import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "−", maximize: pal.max ? "❐" : "□", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    // the button without a body of the rice's style
    readonly property var part: pal.style ? pal.style.quiet : null
    width: pal.buttonSize; height: pal.buttonSize
    Rectangle {
        anchors.fill: parent
        radius: pal.style ? Math.min(width / 2, pal.radius * pal.style.button.radius * 2 / 3) : Math.min(pal.radius / 2, 4)
        color: b.kind === "close" && b.hovered ? pal.red : b.pressed ? (b.part ? b.part.press.fill : pal.line)
             : b.hovered || b.toggled ? (b.part ? b.part.hover.fill : pal.hover) : "transparent"
    }
    Text {
        anchors.centerIn: parent
        text: b.glyph
        color: b.kind === "close" && b.hovered ? "white" : pal.fg
        opacity: b.enabled ? 1 : 0.4
        font.pixelSize: Math.round(pal.buttonSize * 0.55)
    }
}
