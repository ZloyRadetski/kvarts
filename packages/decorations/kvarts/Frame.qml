import QtQuick
Rectangle {
    property QtObject pal
    color: pal.bg
    radius: pal.radius
    border.width: pal.max || pal.border <= 0 ? 0 : 1
    border.color: pal.style ? pal.style.material.window.line : pal.line
}
