import QtQuick
import QtQuick.Controls.impl
import Kvarts 1.0

// A picture made of dots, in the colour of the text, with a caption under it. The dots are ready in the file (black on
// transparent); here they are only coloured, once, when the picture is loaded.
//     Halftone { source: "bust.png"; caption: "Fig. 1"; width: 240; height: 300 }
Item {
    id: root
    property url source: ""
    property string caption: ""
    property color color: Theme.ink
    property bool framed: false              // corner brackets around the picture
    implicitWidth: 240; implicitHeight: 240
    ColorImage {
        id: pic
        anchors { fill: parent; bottomMargin: root.caption ? 24 : 0 }
        source: root.source; color: root.color
        fillMode: Image.PreserveAspectFit; asynchronous: true
    }
    Corners { shown: root.framed; anchors.fill: pic; gap: 0; arm: 12; color: Theme.dim }
    Text {
        visible: text !== ""
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: root.caption; textFormat: Text.PlainText
        color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase
    }
}
