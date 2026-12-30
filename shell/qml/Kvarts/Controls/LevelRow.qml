import QtQuick
import Kvarts 1.0

// A level with its name: [icon] name ………… 42 %, the slider under the name. The icon is a button (mute) when `iconClicks`;
// it is called `iconName` (screen readers, the hint) and is "on" while `dim`.
//     LevelRow { text: "Speakers"; icon: Audio.icon; value: Audio.volume; dim: Audio.muted
//                onMoved: v => Audio.setVolume(v); onIconClicked: Audio.toggleMute() }
Item {
    id: root
    property string text: ""
    property string icon: ""
    property string fallback: ""
    property string app: ""              // a program's own coloured icon (its desktop id or icon name) instead of `icon`
    property real value: 0
    property real step: 0.05
    property bool dim: false
    property bool iconClicks: true
    property string iconName: I18n.tr("Mute")
    property string label: Math.round(value * 100) + " %"
    property Component face: null         // drawn instead of the ruler, see LevelSlider
    property bool big: false             // the main level of a menu: a larger icon plate
    signal moved(real v)
    signal released()                    // the end of a drag, see LevelSlider
    signal canceled()
    signal iconClicked()
    readonly property alias dragging: slider.dragging
    // the main level of a menu may be one thick bar with the icon in it, as the style says
    readonly property bool bar: big && !app && Style.slider.big > 0 && !Style.slider.ticks
    width: parent ? parent.width : 0
    implicitHeight: big ? Theme.levelH : 46

    Cut {
        id: plate
        visible: !root.bar
        width: root.bar ? 0 : root.big ? 40 : 32; height: root.big ? 40 : 32; size: Theme.rCtl; line: Theme.line; anchors.verticalCenter: parent.verticalCenter
        fill: (root.iconClicks && ima.pressed ? Style.button.press : root.iconClicks && ima.hovered ? Style.button.hover : Style.button).fill
        Behavior on fill { ColorAnimation { duration: Anim.fast } }
        Icon { visible: !root.app; anchors.centerIn: parent; name: root.icon; fallback: root.fallback; size: root.big ? 20 : 16
               color: root.dim ? Theme.faint : Theme.inkBright; Behavior on color { ColorAnimation { duration: Anim.change } } }
        AppIcon { visible: !!root.app; anchors.centerIn: parent; app: root.app; size: root.big ? 24 : 20
                  opacity: root.dim ? 0.4 : 1; Behavior on opacity { NumberAnimation { duration: Anim.change } } }
        // a slash across while it is muted
        Rectangle { anchors.centerIn: parent; width: 2; height: root.dim ? parent.height * 0.62 : 0; rotation: -45; color: Theme.red
                    Behavior on height { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } } }
        Press { down: ima.pressed; amount: 0.9 }
        HitArea { id: ima; anchors.fill: parent; visible: root.iconClicks; name: root.iconName; description: root.text; tip: root.iconName
                  checkable: true; checked: root.dim; onClicked: root.iconClicked() }
    }
    Item {
        anchors { left: plate.right; leftMargin: root.bar ? 4 : 12; right: parent.right; rightMargin: 4; top: parent.top; bottom: parent.bottom }
        Text {
            y: root.bar ? 2 : root.big ? 9 : 6; width: parent.width - pct.width - 8; elide: Text.ElideRight
            text: root.text; color: root.dim ? Theme.dim : Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: root.big ? Font.DemiBold : Font.Normal
        }
        Text {
            id: pct; anchors.right: parent.right; y: root.bar ? 2 : root.big ? 9 : 6
            text: root.label; color: root.dim ? Theme.faint : Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
        }
        LevelSlider {
            id: slider
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: root.bar ? 0 : root.big ? 6 : 3 }
            height: root.bar ? Style.slider.big + 14 : 20; thick: root.bar ? Style.slider.big : 0; icon: root.bar ? root.icon : ""
            value: root.value; dim: root.dim; step: root.step; name: root.text; face: root.face
            onMoved: v => root.moved(v)
            onReleased: root.released()
            onCanceled: root.canceled()
            HitArea {
                visible: root.bar && root.iconClicks
                width: height; height: parent.height; least: 0; gap: -4
                name: root.iconName; description: root.text; tip: root.iconName
                checkable: true; checked: root.dim; onClicked: root.iconClicked()
            }
        }
    }
}
