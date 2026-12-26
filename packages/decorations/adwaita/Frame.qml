import QtQuick
Rectangle {
    property QtObject pal
    color: pal.bg
    radius: pal.radius
    // header slightly lighter than the window body
    Rectangle {
        width: parent.width; height: pal.titleHeight; radius: parent.radius
        color: pal.act ? Qt.lighter(pal.bg, 1.25) : pal.bg
        Rectangle { y: parent.height - parent.radius; width: parent.width; height: parent.radius; color: parent.color }
        Rectangle { y: parent.height - 1; width: parent.width; height: 1; color: Qt.darker(pal.bg, 1.4) }
    }
}
