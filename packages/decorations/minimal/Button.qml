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
        anchors.centerIn: parent
        width: b.hovered ? parent.width : Math.round(parent.width * 0.45); height: width; radius: width / 2
        color: b.hovered ? (b.kind === "close" ? pal.red : pal.hover) : (b.kind === "close" && pal.act ? pal.accent : pal.line)
    }
    Text {
        anchors.centerIn: parent
        visible: b.hovered && pal.icons !== "never"
        text: b.glyph
        color: b.kind === "close" ? "white" : pal.fg
        font.pixelSize: Math.round(pal.buttonSize * 0.5)
    }
}
