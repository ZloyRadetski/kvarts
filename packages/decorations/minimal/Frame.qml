import QtQuick
Rectangle {
    property QtObject pal
    color: pal.bg
    radius: pal.radius
    border.width: pal.max ? 0 : 1
    border.color: pal.act ? pal.line : Qt.darker(pal.line, 1.3)
}
