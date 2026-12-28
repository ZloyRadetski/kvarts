import QtQuick
import QtQuick.Shapes
import Kvarts 1.0
import Kvarts.Controls 1.0

// The wheel: hue around it, saturation from the middle outwards, brightness in the strip under it.
Column {
    id: root
    property var picker
    spacing: 8

    Item {
        id: wheel
        // Left and Right go round the wheel, Up and Down away from the middle and back
        activeFocusOnTab: true
        function nudge(dh, ds) {
            root.picker.setHueSaturation(root.picker.hue + dh, Math.max(0, Math.min(1, root.picker.saturation + ds)))
            root.picker.commit()
        }
        Keys.onLeftPressed: nudge(5, 0)
        Keys.onRightPressed: nudge(-5, 0)
        Keys.onUpPressed: nudge(0, 0.05)
        Keys.onDownPressed: nudge(0, -0.05)
        readonly property real radius: width / 2
        width: root.picker.size === "small" ? 170 : root.picker.size === "large" ? 290 : 220
        height: width
        anchors.horizontalCenter: parent.horizontalCenter
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            // ConicalGradient goes counter-clockwise from three o'clock, and so does the hue below
            ShapePath {
                strokeColor: "transparent"
                fillGradient: ConicalGradient {
                    centerX: wheel.radius; centerY: wheel.radius
                    GradientStop { position: 0; color: "#ff0000" } GradientStop { position: 0.1667; color: "#ffff00" }     // data: the wheel of colours
                    GradientStop { position: 0.3333; color: "#00ff00" } GradientStop { position: 0.5; color: "#00ffff" }     // data: the wheel of colours
                    GradientStop { position: 0.6667; color: "#0000ff" } GradientStop { position: 0.8333; color: "#ff00ff" }     // data: the wheel of colours
                    GradientStop { position: 1; color: "#ff0000" }     // data: the wheel of colours
                }
                PathAngleArc { centerX: wheel.radius; centerY: wheel.radius; radiusX: wheel.radius; radiusY: wheel.radius; startAngle: 0; sweepAngle: 360 }
            }
            ShapePath {
                strokeColor: "transparent"
                fillGradient: RadialGradient {
                    centerX: wheel.radius; centerY: wheel.radius; centerRadius: wheel.radius; focalX: centerX; focalY: centerY
                    GradientStop { position: 0; color: "#ffffffff" } GradientStop { position: 1; color: "#00ffffff" }     // data: the wheel of colours
                }
                PathAngleArc { centerX: wheel.radius; centerY: wheel.radius; radiusX: wheel.radius; radiusY: wheel.radius; startAngle: 0; sweepAngle: 360 }
            }
        }
        // darker with the brightness, but never so dark that the hues cannot be told apart
        Rectangle { anchors.fill: parent; radius: wheel.radius; color: "black"; opacity: (1 - root.picker.value) * 0.8 }     // data: darkens the wheel
        Rectangle {
            readonly property real angle: root.picker.hue * Math.PI / 180
            x: wheel.radius + Math.cos(angle) * root.picker.saturation * wheel.radius - 7
            y: wheel.radius - Math.sin(angle) * root.picker.saturation * wheel.radius - 7
            width: 14; height: 14; radius: 7; color: root.picker.color; border.width: 2; border.color: "white"     // data: the mark, seen over any colour
            Rectangle { anchors.fill: parent; anchors.margins: -1; radius: 8; color: "transparent"; border.color: "black" }     // data: the mark, seen over any colour
        }
        MouseArea {
            anchors.fill: parent; cursorShape: Qt.CrossCursor; preventStealing: true
            property bool inside: false     // the corners around the circle are not the wheel
            function put(m) {
                const x = m.x - wheel.radius, y = wheel.radius - m.y
                root.picker.setHueSaturation(Math.atan2(y, x) * 180 / Math.PI, Math.sqrt(x * x + y * y) / wheel.radius)
            }
            onPressed: m => {
                inside = Math.hypot(m.x - wheel.radius, m.y - wheel.radius) <= wheel.radius + 4
                if (inside) put(m)
            }
            onPositionChanged: m => { if (inside) put(m) }
            onReleased: if (inside) root.picker.commit()
            onCanceled: if (inside) root.picker.cancel()
        }
        Corners { shown: wheel.activeFocus }
    }
    PickerStrip { width: parent.width; picker: root.picker; channel: "value" }
    PickerStrip { width: parent.width; picker: root.picker; channel: "alpha"; visible: root.picker.alpha }
    PickerFormats { width: parent.width; picker: root.picker }
    PickerValue { width: parent.width; picker: root.picker }
    PickerSwatches { width: parent.width; picker: root.picker }
}
