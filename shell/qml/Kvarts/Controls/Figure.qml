import QtQuick
import Kvarts 1.0

// Large digits (or a short word) that fill their box edge to edge: the size is taken from the ink of the glyphs, not
// from the line height, so there is no empty band above and below as with Text.Fit.
//     Figure { width: 200; height: 90; text: "07"; sample: "00" }
// `sample`: what the size is worked out for, so that a changing number does not make it jump.
Item {
    id: root
    property string text: ""
    property string sample: text
    property color color: Theme.inkBright
    property string family: Theme.fontUi
    property int weight: Font.Bold
    property int align: Qt.AlignLeft          // Qt.AlignLeft, Qt.AlignHCenter, Qt.AlignRight
    readonly property rect _ink: metrics.tightBoundingRect
    readonly property real _k: _ink.width > 0 && _ink.height > 0 ? Math.min(width / _ink.width, height / _ink.height) : 0
    readonly property real aspect: _ink.height > 0 ? _ink.width / _ink.height : 1      // width for a given height
    readonly property real inkWidth: _ink.width * _k       // what the sample really takes, to place things beside it
    readonly property real inkHeight: _ink.height * _k

    TextMetrics {
        id: metrics
        text: root.sample
        font.family: root.family; font.weight: root.weight; font.pixelSize: 100; font.features: ({ "tnum": 1 })
    }
    Text {
        id: label
        text: root.text
        textFormat: Text.PlainText
        color: root.color
        font.family: root.family; font.weight: root.weight; font.features: ({ "tnum": 1 })
        font.pixelSize: Math.max(1, Math.floor(100 * root._k))
        x: root.align === Qt.AlignHCenter ? (root.width - width) / 2
         : root.align === Qt.AlignRight ? root.width - width + (metrics.advanceWidth - root._ink.x - root._ink.width) * root._k
         : -root._ink.x * root._k
        y: (root.height - root.inkHeight) / 2 - root._ink.y * root._k - baselineOffset
    }
}
