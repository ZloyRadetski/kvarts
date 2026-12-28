import QtQuick

// Dense on purpose: what lies under a whole window is not blurred, a title has to be readable over anything
Rectangle {
    property QtObject pal
    color: pal.bg
    radius: pal.radius
    border.width: pal.max || pal.border <= 0 ? 0 : 1
    border.color: pal.style ? pal.style.material.window.line : pal.line
}
