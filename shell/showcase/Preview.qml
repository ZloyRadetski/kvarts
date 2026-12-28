import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A rice in one picture: every material and the usual parts over its wallpaper. `kvarts-ctl rice preview` takes it.
// Only what the rice itself brings and made-up words are in it, nothing of the user's.
Item {
    id: root
    property string picture: ""     // the wallpaper of the rice; without one the colours of the theme stand there
    readonly property bool ready: ground.status !== Image.Loading
    width: 960; height: 600
    Item {
        id: behind
        anchors.fill: parent
        Rectangle { anchors.fill: parent
            gradient: Gradient { GradientStop { position: 0; color: Theme.raised } GradientStop { position: 1; color: Theme.well } } }
        Image { id: ground; anchors.fill: parent; source: root.picture ? "file://" + root.picture : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize: Qt.size(1920, 1200) }
    }
    // the plates of glass in this window bend this
    readonly property ShaderEffectSource glassPicture: ShaderEffectSource { sourceItem: behind; textureSize: Qt.size(480, 300) }

    Surface {
        material: "window"
        x: 40; y: 48; width: 540; height: 376
        Text { x: 24; y: 20; text: I18n.tr("Settings"); color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: 26; font.weight: Font.Bold }
        Column {
            x: 24; y: 76; width: parent.width - 48; spacing: 18
            Row { spacing: 12
                TextButton { text: I18n.tr("Apply"); on: true } TextButton { text: I18n.tr("Cancel") }
                Tag { anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("New") } Tag { anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("On"); on: true }
            }
            Segmented { width: parent.width; current: "b"; options: [{ id: "a", text: I18n.tr("Saving") }, { id: "b", text: I18n.tr("Balance") }, { id: "c", text: I18n.tr("Full power") }] }
            LevelSlider { width: parent.width; value: 0.64 }
            SwitchRow { width: parent.width; text: I18n.tr("Do not disturb"); sub: I18n.tr("Notifications gather quietly"); checked: true }
            SwitchRow { width: parent.width; text: I18n.tr("Night light"); sub: I18n.tr("From 21:00 to 7:00") }
        }
    }
    MenuPane {
        x: 620; y: 156; width: 300; height: 268; title: I18n.tr("Sound")
        content: Component { MenuColumn { spacing: 8
            LevelRow { width: parent.width; text: I18n.tr("Headphones"); icon: "audio-volume-high"; value: 0.64; big: true }
            MenuRow { width: parent.width; text: I18n.tr("Headphones"); current: true }
            MenuRow { width: parent.width; text: I18n.tr("Speakers") }
            MenuRow { width: parent.width; text: "HDMI" }
        } }
    }
    Surface {
        material: "popup"
        x: 620; y: 48; width: 300; height: 84
        Icon { x: 16; anchors.verticalCenter: parent.verticalCenter; size: 32; name: "clock" }
        Column { x: 64; anchors.verticalCenter: parent.verticalCenter; spacing: 4
            Text { text: "Anna"; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
            Text { text: I18n.tr("See you at seven"); color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote } }
    }
    Surface {
        material: "panel"
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 24 }
        width: bar.width + 40; height: 60
        Row { id: bar; anchors.centerIn: parent; spacing: 18
            Repeater { model: ["folder", "find", "utilities-terminal", "document-properties"]
                Icon { required property string modelData; anchors.verticalCenter: parent.verticalCenter; size: 28; name: modelData } }
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 1; height: 28; color: Theme.line }
            Text { anchors.verticalCenter: parent.verticalCenter; text: "12:30"; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: 18; font.weight: Font.DemiBold } }
    }
}
