import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "–", maximize: pal.max ? "❐" : "□", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    width: pal.buttonSize; height: pal.buttonSize
    Rectangle {
        anchors.fill: parent; radius: width / 2
        color: b.pressed ? Qt.lighter(pal.bg, 1.9) : b.hovered ? Qt.lighter(pal.bg, 1.7) : Qt.lighter(pal.bg, 1.5)
    }
    Text {
        anchors.centerIn: parent; text: b.glyph; color: pal.fg; font.bold: true
        opacity: b.enabled ? 1 : 0.4
        font.pixelSize: Math.round(pal.buttonSize * 0.45)
    }
}
