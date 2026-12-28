import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the battery and brightness applet: the battery, the power profile, the screens, the night light
MenuColumn {
    id: root
    property int step: 5
    property string batteryState: ""
    property string batteryIcon: ""
    readonly property bool night: Config.get("display.night.on", false)

    // ---- the battery: its charge, what it is doing beside it, and a ruler
    Item {
        visible: Power.hasBattery
        width: parent.width; height: 64
        Cut {
            id: cell; width: 40; height: 40; size: Theme.rCtl; fill: Style.tile.fill; line: Style.tile.line; anchors.verticalCenter: parent.verticalCenter
            Icon { anchors.centerIn: parent; name: root.batteryIcon; size: 20; color: Theme.inkBright }
        }
        Column {
            anchors { left: cell.right; leftMargin: 12; right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
            spacing: 6
            Item {
                width: parent.width; height: pct.implicitHeight
                Text { id: pct; text: Power.percent + " %"; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fRow; font.weight: Font.Bold }
                Text { anchors { right: parent.right; baseline: pct.baseline } text: Power.percent <= 15 && !Power.charging ? [I18n.tr("Low battery"), root.batteryState].filter(s => !!s).join(" · ") : root.batteryState
                       color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
            }
            TickRuler {
                width: parent.width; height: 12; marked: false
                value: Power.percent / 100; color: Power.percent <= 15 && !Power.charging ? Theme.red : Theme.accent
                Behavior on value { NumberAnimation { duration: Anim.ms(400); easing.type: Easing.OutCubic } }
            }
        }
    }

    SectionLabel { text: I18n.tr("Power profile"); visible: Power.profiles.length > 0 }
    Segmented {
        visible: Power.profiles.length > 0
        options: Power.profiles.map(p => ({
            id: p,
            text: p === "performance" ? I18n.tr("Performance") : p === "balanced" ? I18n.tr("Balanced") : I18n.tr("Power saver"),
            icon: p === "performance" ? "power-profile-performance-symbolic" : p === "balanced" ? "power-profile-balanced-symbolic" : "power-profile-power-saver-symbolic" }))
        current: Power.profile
        onPicked: id => Power.setProfile(id)
    }

    SectionLabel { text: I18n.tr("Screens"); visible: screens.visible; note: String(Brightness.displays.length).padStart(2, "0") }
    Column {
        id: screens
        visible: Brightness.displays.length > 0
        width: parent.width
        Repeater {
            // by count: the list is rebuilt on every change, and a slider must survive being dragged
            model: Brightness.displays.length
            LevelRow {
                required property int index
                readonly property var d: Brightness.displays[index] || ({ id: "", name: "", percent: 0 })
                iconClicks: false
                text: d.name || I18n.tr("Built-in screen")
                icon: "video-display-brightness-symbolic"
                value: d.percent / 100; step: root.step / 100; label: d.percent + " %"
                onMoved: v => Brightness.set(d.id, v * 100)
            }
        }
    }

    SectionLabel { text: I18n.tr("Night light") }
    SwitchRow {
        text: I18n.tr("Warmer colors"); icon: "weather-clear-night-symbolic"
        checked: root.night
        onToggled: on => Config.set("display.night.on", on)
    }
    SettingLevel {
        // saved once the slider has settled: every value makes KWin read its settings again
        visible: root.night
        text: I18n.tr("Warmth")
        icon: "color-picker-symbolic"; fallback: "weather-clear-night-symbolic"
        key: "display.night.temperature"; initial: 4500; from: 6500; to: 1000; unit: 100
        label: number + "K"
    }
}
