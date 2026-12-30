import QtQuick
import Kvarts 1.0

// A row for a level, drawn as a wedge of grain: an icon that may be a button (mute), the wedge to drag, the number.
// Used as a LevelRow is, where a menu is drawn in grain.
//     GrainLevel { text: "Microphone"; icon: "audio-input-microphone-symbolic"; value: Audio.micVolume; dim: Audio.micMuted
//                  onMoved: v => Audio.setMicVolume(v); onIconClicked: Audio.toggleMicMute() }
// `text` stands above the wedge when `named`; it is always what a screen reader hears.
Item {
    id: root
    property string text: ""
    property bool named: false
    property string icon: ""
    property bool iconClicks: true
    property string iconTip: dim ? I18n.tr("Unmute") : I18n.tr("Mute")
    property real value: 0
    property real step: 0.05
    property bool dim: false
    property color endColor: Theme.inkBright
    property string label: String(Math.round(value * 100))
    readonly property alias dragging: wedge.dragging
    signal moved(real value)
    signal released()
    signal canceled()
    signal iconClicked()
    width: parent ? parent.width : 0
    implicitHeight: (named ? name.implicitHeight + 2 : 0) + 34

    Text { id: name; visible: root.named; x: wedge.x; width: wedge.width; elide: Text.ElideRight; text: root.text; textFormat: Text.PlainText
           color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
    GlyphButton { visible: root.iconClicks; anchors { left: parent.left; leftMargin: -6; verticalCenter: wedge.verticalCenter } quiet: true
                  icon: root.icon; tip: root.iconTip; onClicked: root.iconClicked() }
    Icon { visible: !root.iconClicks; anchors.verticalCenter: wedge.verticalCenter; name: root.icon; size: 16; color: Theme.ink }
    GrainSlider {
        id: wedge
        anchors { left: parent.left; leftMargin: 34; right: number.left; rightMargin: Theme.s2; bottom: parent.bottom; bottomMargin: 2 }
        height: 30; name: root.text; grain: 8
        value: root.value; step: root.step; dim: root.dim; endColor: root.endColor
        cell: (x, y, w, h) => (h - y) / h <= 0.18 + 0.82 * x / w ? [3.5, 1.4, x / w] : null
        onMoved: v => root.moved(v)
        onReleased: root.released()
        onCanceled: root.canceled()
    }
    Text { id: number; anchors { right: parent.right; verticalCenter: wedge.verticalCenter } width: Math.max(36, implicitWidth); horizontalAlignment: Text.AlignRight
           text: root.label; color: root.dim ? Theme.dim : Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold }
}
