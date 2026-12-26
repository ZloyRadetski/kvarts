import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "—", maximize: pal.max ? "❐" : "☐", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    width: Math.round(pal.buttonSize * 1.4); height: pal.titleHeight
    Rectangle {
        anchors.fill: parent
        color: b.kind === "close" && b.hovered ? "#c42b1c" : b.pressed ? pal.line : b.hovered || b.toggled ? pal.hover : "transparent"
    }
    Text {
        anchors.centerIn: parent
        text: b.glyph
        color: b.kind === "close" && b.hovered ? "white" : pal.fg
        opacity: b.enabled ? 1 : 0.4
        font.pixelSize: Math.round(pal.buttonSize * 0.42)
    }
}
