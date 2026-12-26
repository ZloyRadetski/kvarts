import QtQuick
import org.kde.kwin.decoration
DecorationButton {
    id: b
    property QtObject pal
    property string kind
    readonly property string glyph: ({ close: "✕", minimize: "_", maximize: pal.max ? "❐" : "□", pin: "●", above: "▲",
                                       below: "▼", shade: "⌃", help: "?", menu: "≡", appmenu: "☰" })[kind] || ""
    width: pal.buttonSize; height: pal.buttonSize - 2
    Rectangle {
        anchors.fill: parent; color: "#c0c0c0"
        // raised bevel, sunken while pressed
        Rectangle { anchors.fill: parent; color: "transparent"; border.width: 1; border.color: b.pressed ? "#404040" : "#ffffff" }
        Rectangle { x: 1; y: parent.height - 1; width: parent.width - 1; height: 1; color: b.pressed ? "#ffffff" : "#404040" }
        Rectangle { x: parent.width - 1; y: 1; width: 1; height: parent.height - 1; color: b.pressed ? "#ffffff" : "#404040" }
    }
    Text {
        anchors.centerIn: parent; anchors.verticalCenterOffset: b.pressed ? 1 : 0; anchors.horizontalCenterOffset: b.pressed ? 1 : 0
        text: b.glyph; color: "black"; font.bold: true
        font.pixelSize: Math.round(pal.buttonSize * 0.6)
    }
}
