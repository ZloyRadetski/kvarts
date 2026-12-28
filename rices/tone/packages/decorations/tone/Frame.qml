import QtQuick

// The title bar and the window are one surface: its edge is told by the tone, a line is drawn only if the style has one
Rectangle {
    property QtObject pal
    color: pal.bg
    radius: pal.radius
    border.width: pal.max || pal.border <= 0 || !pal.style || pal.style.material.window.line_width === 0 ? 0 : 1
    border.color: pal.style ? pal.style.material.window.line : "transparent"
}
