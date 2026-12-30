import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the battery and brightness applet. Its picture is the battery as a crystal; below it the power profile, the
// screens, each as bright as it really is, and the night light. Without a battery the screens are the picture.
MenuColumn {
    id: root
    property int step: 5
    property string batteryState: ""
    spacing: 12
    readonly property bool night: Config.get("display.night.on", false)
    readonly property bool low: Power.percent <= 15 && !Power.charging
    readonly property int screens: Brightness.displays.length

    property Component hero: Power.hasBattery ? battery : screens > 0 ? light : null
    Component {
        id: battery
        Item {
            implicitHeight: 256
            function play() { stone.play() }
            Crystal { id: stone; anchors { right: parent.right; rightMargin: Theme.s3 } y: 14; charge: Power.percent / 100; color: root.low ? Theme.redBright : Theme.inkBright }
            Figure { id: number; x: Theme.s3 + Theme.s1; y: Theme.headH + Theme.s3; width: stone.x - x; height: Math.round(Theme.fHero * 2.2); weight: Font.ExtraBold
                     text: String(Math.round(Power.percent)); sample: Power.percent >= 100 ? "100" : "00"; color: root.low ? Theme.redBright : Theme.inkBright }
            Column {
                x: number.x; width: stone.x - x; anchors { top: number.bottom; topMargin: Theme.s3 + Theme.s1 } spacing: Theme.s1
                Text { text: root.low ? I18n.tr("Low battery") : I18n.tr("% charge"); color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                Text { width: parent.width; elide: Text.ElideRight; text: root.batteryState; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
            }
        }
    }
    Component {
        id: light
        Item { implicitHeight: Theme.headH + shown.implicitHeight + Theme.s3
               Screens { id: shown; x: Theme.s3 + Theme.s1; y: Theme.headH; width: parent.width - 2 * x } }
    }

    // The screens: a plate of grain that shines as bright as the screen does, and is dragged to change it
    component Screens: Grid {
        id: grid
        columns: Math.max(1, Math.min(2, root.screens)); columnSpacing: Theme.s3; rowSpacing: Theme.s3
        Repeater {
            // by count: the list is rebuilt on every change, and a slider must survive being dragged
            model: root.screens
            Column {
                id: one
                required property int index
                readonly property var d: Brightness.displays[index] || ({ id: "", name: "", percent: 0 })
                width: (grid.width - (grid.columns - 1) * grid.columnSpacing) / grid.columns; spacing: Theme.s2
                Cut {
                    width: parent.width; height: Math.round(Math.min(132, width * 0.56)); size: Theme.rCtl; fill: Theme.well; line: Theme.plate
                    LevelSlider {
                        id: slider
                        anchors { fill: parent; margins: 5 }
                        name: one.d.name || I18n.tr("Built-in screen"); value: one.d.percent / 100; step: root.step / 100
                        onMoved: v => Brightness.set(one.d.id, v * 100)
                        face: Component { Grain { grain: 7; arrives: false; cell: () => [3.5, 0, 0]; grow: (0.15 + 0.85 * slider.shown) / 1.6 } }
                    }
                }
                Item {
                    width: parent.width; height: percent.implicitHeight
                    Text { width: parent.width - percent.width - Theme.s2; elide: Text.ElideRight; text: slider.name; textFormat: Text.PlainText; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    Text { id: percent; anchors.right: parent.right; text: one.d.percent + " %"; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold }
                }
            }
        }
    }

    SectionLabel { text: I18n.tr("Power profile"); visible: profiles.visible }
    Row {
        id: profiles
        visible: Power.profiles.length > 0
        width: parent.width; spacing: Theme.s2
        Repeater {
            model: Power.profiles
            TextButton {
                required property string modelData
                width: (profiles.width - (Power.profiles.length - 1) * Theme.s2) / Power.profiles.length; height: 40
                text: modelData === "performance" ? I18n.trc("power", "Performance") : modelData === "balanced" ? I18n.trc("power", "Balanced") : I18n.trc("power", "Saver")
                chosen: Power.profile === modelData; onClicked: Power.setProfile(modelData)
            }
        }
    }

    SectionLabel { text: I18n.tr("Brightness"); visible: below.active; note: root.screens > 1 ? String(root.screens).padStart(2, "0") : "" }
    Loader { id: below; width: parent.width; active: Power.hasBattery && root.screens > 0; visible: active; sourceComponent: Screens { width: below.width } }

    SectionLabel { text: I18n.tr("Night light") }
    SwitchRow {
        text: I18n.tr("Warmer colors"); icon: "night-light-symbolic"
        checked: root.night
        onToggled: on => Config.set("display.night.on", on)
    }
    SettingLevel {
        // saved once the slider has settled: every value makes KWin read its settings again
        id: warmth
        visible: root.night
        text: I18n.tr("Warmth")
        icon: "weather-clear-symbolic"; fallback: "night-light-symbolic"
        key: "display.night.temperature"; initial: 4500; from: 6500; to: 1000; unit: 100
        label: number + " K"
        face: Component {
            Grain {
                id: beads
                readonly property int at: Math.max(0, Math.min(cols - 1, Math.floor(warmth.value * cols)))
                grain: 14; arrives: false; of: at
                cell: x => { const i = Math.floor((x - fromX) / grain); return [i === at ? 7 : i < at ? 3.8 : 2, 0, 0] }
                color: Theme.inkBright
                endColor: Theme.light ? "#a34a00" : "#ff9a3c"     // data: the light of a warm screen
            }
        }
    }
}
