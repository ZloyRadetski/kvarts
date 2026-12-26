import QtQuick
import Kvarts 1.0

// The notation tabs of the colour picker (HEX, RGB, …), the ones the user left on. `picker` is the ColorModel.
// Tab comes to the chosen one, Left and Right choose along them.
Row {
    id: root
    property var picker
    visible: picker.formats.length > 1
    spacing: 3
    function go(to) {
        if (to < 0 || to >= picker.formats.length) return
        picker.setFormat(picker.formats[to])
        tabs.itemAt(to).take()
    }
    Repeater {
        id: tabs
        model: root.picker.formats
        delegate: Surface {
            id: tab
            required property string modelData
            required property int index
            function take() { hit.forceActiveFocus(Qt.TabFocusReason) }
            readonly property bool on: root.picker.notation === modelData
            width: (root.width - 3 * (root.picker.formats.length - 1)) / root.picker.formats.length; height: 24; radius: Theme.rTag
            color: on ? Theme.raised : Theme.button; border.width: on ? 2 : 1; border.color: on ? Theme.accent : Theme.line
            Text { anchors.centerIn: parent; text: parent.modelData.toUpperCase(); color: parent.on ? Theme.inkBright : Theme.dim
                   font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
            HitArea {
                id: hit
                anchors.fill: parent; least: 28; gap: 1
                name: tab.modelData.toUpperCase(); role: Accessible.RadioButton
                checkable: true; checked: tab.on; tabFocus: tab.on
                onClicked: root.picker.setFormat(tab.modelData)
                Keys.onLeftPressed: root.go(tab.index - 1)
                Keys.onRightPressed: root.go(tab.index + 1)
            }
        }
    }
}
