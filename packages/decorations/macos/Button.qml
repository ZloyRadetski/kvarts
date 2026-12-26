import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "−", maximize: pal.max ? "−" : "+", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    readonly property color dot: ({ close: "#ff5f57", minimize: "#febc2e", maximize: "#28c840" })[kind] || "#8e8e97"
    width: pal.buttonSize; height: pal.buttonSize
    Rectangle {
        anchors.centerIn: parent
        width: Math.round(parent.width * 0.75); height: width; radius: width / 2
        color: pal.act || b.hovered ? b.dot : "#4a4a50"
        border.width: 1; border.color: Qt.darker(color, 1.25)
        Text {
            anchors.centerIn: parent
            visible: pal.icons === "always" || (pal.icons === "hover" && b.hovered)
            text: b.glyph
            color: Qt.darker(b.dot, 2.6)
            font.pixelSize: Math.round(parent.width * 0.65); font.bold: true
        }
    }
}
