import QtQuick
import Kvarts 1.0

// The colour as text (Enter takes any notation, whatever the chosen one is), the eyedropper and Copy.
// `picker` is the ColorModel.
Column {
    id: root
    property var picker
    spacing: 8
    Field {
        id: typed
        width: parent.width
        readonly property string now: root.picker.text
        onNowChanged: text = now
        Component.onCompleted: text = now
        onAccepted: if (!root.picker.enter(text)) text = now
    }
    Row {
        spacing: 6
        TextButton { visible: root.picker.eyedropper; text: I18n.tr("Eyedropper"); enabled: !root.picker.picking; onClicked: root.picker.pickScreen() }
        TextButton { text: I18n.tr("Copy"); onClicked: root.picker.copy() }
    }
}
