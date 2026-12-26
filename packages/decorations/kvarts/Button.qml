import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "−", maximize: pal.max ? "❐" : "□", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    width: pal.buttonSize; height: pal.buttonSize
    Rectangle {
        anchors.fill: parent
        radius: Math.min(pal.radius / 2, 4)
        color: b.kind === "close" && b.hovered ? pal.red : b.pressed ? pal.line : b.hovered || b.toggled ? pal.hover : "transparent"
    }
    Text {
        anchors.centerIn: parent
        text: b.glyph
        color: b.kind === "close" && b.hovered ? "white" : pal.fg
        opacity: b.enabled ? 1 : 0.4
        font.pixelSize: Math.round(pal.buttonSize * 0.55)
    }
}
