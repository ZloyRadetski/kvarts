import QtQuick
// grey bevelled outer frame + a gradient title strip in the theme's accent
Rectangle {
    property QtObject pal
    color: "#c0c0c0"
    Rectangle { anchors.fill: parent; color: "transparent"; border.width: 1; border.color: "#404040" }
    Rectangle { anchors { fill: parent; margins: 1 } color: "transparent"; border.width: 1; border.color: "#ffffff" }
    Rectangle {
        x: pal.border; y: pal.border; width: parent.width - 2 * pal.border; height: pal.titleHeight - 2
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: pal.act ? Qt.darker(pal.accent, 1.6) : "#7f7f7f" }
            GradientStop { position: 1; color: pal.act ? pal.accent : "#b5b5b5" }
        }
    }
}
