import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The square: saturation and brightness across it, hue in the strip under it.
// A picker package is the body of the window only; the header, OK and Cancel are the window's (packages/README.md).
Column {
    id: root
    property var picker          // ColorModel: the whole logic
    spacing: 8

    Rectangle {
        width: parent.width
        // the arrows move the point, with Shift in larger steps
        activeFocusOnTab: true
        function nudge(ds, dv, event) {
            const step = event.modifiers & Qt.ShiftModifier ? 0.1 : 0.02
            root.picker.setSaturationValue(root.picker.saturation + ds * step, root.picker.value + dv * step)
            root.picker.commit()
        }
        Keys.onLeftPressed: event => nudge(-1, 0, event)
        Keys.onRightPressed: event => nudge(1, 0, event)
        Keys.onUpPressed: event => nudge(0, 1, event)
        Keys.onDownPressed: event => nudge(0, -1, event)
        height: root.picker.size === "small" ? 140 : root.picker.size === "large" ? 250 : 190
        color: Qt.hsva(root.picker.hue / 360, 1, 1, 1)
        Rectangle { anchors.fill: parent; gradient: Gradient { orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#ffffffff" } GradientStop { position: 1; color: "#00ffffff" } } }     // data: the square of colours
        Rectangle { anchors.fill: parent; gradient: Gradient {
            GradientStop { position: 0; color: "#00000000" } GradientStop { position: 1; color: "#ff000000" } } }     // data: the square of colours
        // the window behind is paper: the corners of the square are cut into it
        Cut { anchors.fill: parent; hole: true; size: Theme.rTile; fill: Theme.paper; line: Theme.plate }
        Rectangle { x: root.picker.saturation * parent.width - 6; y: (1 - root.picker.value) * parent.height - 6; width: 12; height: 12
                    color: "transparent"; border.width: 2; border.color: "white"     // data: the mark, seen over any colour
                    Rectangle { anchors.fill: parent; anchors.margins: 2; color: "transparent"; border.color: "black" } }     // data: the mark, seen over any colour
        MouseArea {
            anchors.fill: parent; cursorShape: Qt.CrossCursor; preventStealing: true
            function put(m) { root.picker.setSaturationValue(m.x / width, 1 - m.y / height) }
            onPressed: m => put(m)
            onPositionChanged: m => put(m)
            onReleased: root.picker.commit()
            onCanceled: root.picker.cancel()
        }
        Corners { shown: parent.activeFocus }
    }
    PickerStrip { width: parent.width; picker: root.picker; channel: "hue" }
    PickerStrip { width: parent.width; picker: root.picker; channel: "alpha"; visible: root.picker.alpha }
    PickerFormats { width: parent.width; picker: root.picker }
    PickerValue { width: parent.width; picker: root.picker }
    PickerSwatches { width: parent.width; picker: root.picker }
}
