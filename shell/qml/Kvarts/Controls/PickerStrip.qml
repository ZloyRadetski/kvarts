import QtQuick
import Kvarts 1.0

// A strip of the colour picker: channel "hue", "value" (brightness) or "alpha". `picker` is the ColorModel.
// Tab reaches it; Left/Right (and Up/Down) move the mark, Home and End go to the ends. Enter is left to the window.
Item {
    id: root
    property var picker
    property string channel: "hue"
    implicitHeight: 20
    readonly property real at: channel === "hue" ? picker.hue / 360 : channel === "value" ? picker.value : picker.opacityValue
    function set(x) {
        x = Math.max(0, Math.min(1, x))
        if (channel === "hue") picker.setHue(x * 359.9)
        else if (channel === "value") picker.setValue(x)
        else picker.setAlpha(x)
    }
    function step(x) { set(x); picker.commit() }
    // a degree of the hue is nothing to see: five at a time
    readonly property real stride: channel === "hue" ? 5 / 360 : 0.02
    activeFocusOnTab: true
    Keys.onLeftPressed: step(at - stride)
    Keys.onRightPressed: step(at + stride)
    Keys.onDownPressed: step(at - stride)
    Keys.onUpPressed: step(at + stride)
    Keys.onPressed: e => {
        if (e.key !== Qt.Key_Home && e.key !== Qt.Key_End) return
        step(e.key === Qt.Key_Home ? 0 : 1)
        e.accepted = true
    }
    // a slider tells its `value`
    readonly property real value: Math.round(at * 100) / 100
    Accessible.role: Accessible.Slider
    Accessible.name: channel === "hue" ? I18n.tr("Hue") : channel === "value" ? I18n.tr("Brightness") : I18n.tr("Opacity")
    Accessible.description: Math.round(at * 100) + " %"
    Accessible.focusable: true
    Accessible.onIncreaseAction: step(at + stride)
    Accessible.onDecreaseAction: step(at - stride)
    Checker { anchors.fill: parent; cell: 7; visible: root.channel === "alpha" }
    Rectangle {
        anchors.fill: parent; visible: root.channel === "hue"
        gradient: Gradient { orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#ff0000" } GradientStop { position: 0.1667; color: "#ffff00" }   // data: the hues
            GradientStop { position: 0.3333; color: "#00ff00" } GradientStop { position: 0.5; color: "#00ffff" }   // data: the hues
            GradientStop { position: 0.6667; color: "#0000ff" } GradientStop { position: 0.8333; color: "#ff00ff" }   // data: the hues
            GradientStop { position: 1; color: "#ff0000" } }   // data: the hues
    }
    Rectangle {
        anchors.fill: parent; visible: root.channel !== "hue"
        gradient: Gradient { orientation: Gradient.Horizontal
            GradientStop { position: 0; color: root.channel === "value" ? "#000000" : Qt.hsva(root.picker.hue / 360, root.picker.saturation, root.picker.value, 0) }   // data: no brightness is black
            GradientStop { position: 1; color: Qt.hsva(root.picker.hue / 360, root.picker.saturation, root.channel === "value" ? 1 : root.picker.value, 1) } }
    }
    Rectangle { x: root.at * (parent.width - 6); y: -2; width: 6; height: parent.height + 4; color: "transparent"; border.width: 2; border.color: "white"   // data: the mark is seen on any colour
                Rectangle { anchors.fill: parent; anchors.margins: 2; color: "transparent"; border.color: "black" } }   // data: as above
    Corners { shown: root.activeFocus }
    MouseArea {
        anchors.fill: parent; anchors.topMargin: -3; anchors.bottomMargin: -3; preventStealing: true
        function put(m) { root.set(m.x / width) }
        onPressed: m => put(m)
        onPositionChanged: m => put(m)
        onReleased: root.picker.commit()
        onCanceled: root.picker.cancel()
    }
}
