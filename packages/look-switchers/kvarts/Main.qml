import QtQuick
import QtQuick.Effects
import Kvarts 1.0
import Kvarts.Controls 1.0

// The Kvarts look switcher: slanted cards, the chosen one large in the middle and its neighbours as narrow strips.
// The window, the keys and the ways out are the platform's; this only draws `model` (see docs/SWITCHER.md).
Item {
    id: root
    property var model
    readonly property real tilt: Math.tan(Config.get("looks.tilt", 12) * Math.PI / 180)
    readonly property bool labels: Config.get("looks.labels", true)
    readonly property int half: Math.floor(Config.get("looks.visible", 7) / 2)
    readonly property real cardW: Math.min(Config.get("looks.card_width", 640), width * 0.6)
    readonly property real cardH: Math.round(cardW * (height > 0 ? height / width : 0.5625))
    readonly property real stripW: Math.round(cardW * 0.17)
    readonly property real stripH: Math.round(cardH * 0.9)
    readonly property real gap: 14

    // straight on a leaning card, so that the words are not slanted
    component Tag: Surface {
        property alias text: words.text
        property bool strong: false
        property real room: 240
        width: words.width + 20; height: words.height + 10
        radius: Theme.radius * Style.tag.radius
        color: strong ? Style.tag.on.fill : Theme.paper      // over pictures: never without a fill
        border.color: strong ? Style.tag.on.line : Style.tag.line
        transform: Matrix4x4 { matrix: Qt.matrix4x4(1, root.tilt, 0, -root.tilt * height / 2,  0, 1, 0, 0,  0, 0, 1, 0,  0, 0, 0, 1) }
        Text {
            id: words
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.room); elide: Text.ElideRight
            color: parent.strong ? Style.tag.on.text : Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold
        }
    }

    Segmented {
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(24, (root.height - root.cardH) / 2 - 64)
        width: Math.min(420, root.width - 48)
        options: [{ id: "desktop", text: I18n.tr("Desktop") }, { id: "wallpaper", text: I18n.tr("Wallpaper") }, { id: "profile", text: I18n.tr("Profile") }]
        current: root.model ? root.model.tab : ""
        onPicked: id => root.model.setTab(id)
    }

    Text {
        anchors.centerIn: parent
        visible: !!root.model && root.model.cards.length === 0
        width: Math.min(420, parent.width - 48)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        color: Theme.inkBright
        font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        text: I18n.tr("No presets yet. Save one in the widget editor, on the Presets tab.")
    }

    Repeater {
        model: root.model ? root.model.cards : []
        delegate: Item {
            id: card
            required property var modelData
            required property int index
            readonly property int d: index - root.model.index
            readonly property bool chosen: d === 0
            readonly property real lean: root.tilt * height       // how far the top edge is from the bottom one
            width: chosen ? root.cardW : root.stripW
            height: chosen ? root.cardH : root.stripH
            x: root.width / 2 + (chosen ? -root.cardW / 2
                : d > 0 ? root.cardW / 2 + root.gap + (d - 1) * (root.stripW + root.gap)
                : -root.cardW / 2 - root.gap - root.stripW + (d + 1) * (root.stripW + root.gap))
            y: (root.height - height) / 2
            visible: opacity > 0
            opacity: Math.abs(d) <= root.half ? 1 : 0
            z: chosen ? 1 : 0
            Behavior on x { NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on height { NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: Anim.ms(160) } }
            // the card leans, what is on it stands straight (the opposite lean)
            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -root.tilt, 0, card.lean / 2,  0, 1, 0, 0,  0, 0, 1, 0,  0, 0, 0, 1) }

            Item {
                anchors.fill: parent
                layer.enabled: true
                layer.smooth: true
                layer.effect: MultiEffect { maskEnabled: true; maskSource: mask; maskThresholdMin: 0.5; maskSpreadAtMin: 0.2 }
                Item {
                    x: -card.lean / 2
                    width: card.width + card.lean; height: card.height
                    transform: Matrix4x4 { matrix: Qt.matrix4x4(1, root.tilt, 0, -card.lean / 2,  0, 1, 0, 0,  0, 0, 1, 0,  0, 0, 0, 1) }
                    // a sample of the colours: for a card without a picture
                    Rectangle {
                        anchors.fill: parent
                        color: card.modelData.colors.paper
                        Column {
                            anchors.centerIn: parent
                            visible: picture.status !== Image.Ready
                            spacing: 8
                            Rectangle { width: card.width * 0.5; height: 10; color: card.modelData.colors.ink }
                            Rectangle { width: card.width * 0.3; height: 10; color: card.modelData.colors.accent }
                        }
                    }
                    Image {
                        id: picture
                        anchors.fill: parent
                        source: card.visible ? card.modelData.picture : ""
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                        sourceSize.width: Math.round(root.cardW * 1.5)
                    }
                    // the preset's widgets as they look in use; their places until the picture is there
                    Image {
                        id: shot
                        x: card.lean / 2; width: card.width; height: card.height
                        source: card.chosen && card.modelData.widgets.length ? root.model.shots[card.modelData.id] || "" : ""
                    }
                    Repeater {
                        model: card.chosen && shot.status !== Image.Ready ? card.modelData.widgets : []
                        Rectangle {
                            required property var modelData
                            x: card.lean / 2 + modelData.x * card.width; y: modelData.y * card.height
                            width: modelData.width * card.width; height: modelData.height * card.height
                            radius: 3; color: Qt.rgba(1, 1, 1, 0.3); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.8)     // data: a widget's place, seen over any picture
                        }
                    }
                }
                Rectangle { anchors.fill: parent; color: "#000000"; opacity: card.chosen ? 0 : 0.5; Behavior on opacity { NumberAnimation { duration: Anim.ms(220) } } }     // data: a shade over a picture
            }
            Cut { id: mask; anchors.fill: parent; size: Theme.radius + 8; fill: "black"; visible: false; layer.enabled: true; layer.smooth: true }     // data: mask
            Cut {
                anchors.fill: parent
                size: Theme.radius + 8
                fill: "transparent"
                lineWidth: card.chosen ? 2 : Theme.border
                line: card.chosen ? Theme.accent : Theme.plate
            }
            HitArea {
                anchors.fill: parent
                tabFocus: false; pointing: true      // the window has the keys: arrows choose, Enter applies
                role: Accessible.ListItem
                name: [card.modelData.title, card.modelData.subtitle, card.modelData.current ? I18n.tr("Current") : ""].filter(x => x).join(", ")
                Accessible.selectable: true
                Accessible.selected: card.chosen
                onClicked: card.chosen ? root.model.apply() : root.model.step(card.d)
            }

            Tag {
                visible: root.labels && card.chosen && card.modelData.current
                x: 24; y: 16
                strong: true
                text: I18n.tr("Current")
            }
            Column {
                visible: root.labels && card.chosen
                anchors { left: parent.left; bottom: parent.bottom; leftMargin: 24; bottomMargin: 16 }
                spacing: 4
                Tag { text: card.modelData.title; room: card.width - 80 }
                Tag { visible: card.modelData.subtitle !== ""; text: card.modelData.subtitle; room: card.width - 80; opacity: 0.85 }
            }
        }
    }
}
