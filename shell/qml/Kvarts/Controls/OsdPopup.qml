import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// The indicator of the `osd` slot: draws what `Osd` says, for a moment, and takes no clicks. A whole package is
// `OsdPopup {}`, with the look below; what it does is a setting (packages/osd/kvarts/settings.toml)
PanelWindow {
    id: win
    // ---- the look, for the package
    property bool pill: false       // one value is one line, a thick bar and its number in a round plate; else a name over a ruler
    readonly property string pos: Config.get("osd.kvarts.position", "bottom")
    property bool open: false
    // at a side of the screen one value stands upright and is filled from below
    readonly property bool side: pos === "left" || pos === "right"
    readonly property bool upright: side && !rows && Osd.value >= 0
    readonly property bool bar: Style.slider.big > 0 && !Style.slider.ticks
    anchors.top: pos === "top"
    anchors.bottom: pos === "bottom"
    anchors.left: pos === "left"
    anchors.right: pos === "right"
    margins.left: 16
    margins.right: 16
    margins.top: 72
    margins.bottom: 96
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    // KWin and its glass know the layer by this name: without one the plate gets no glass
    WlrLayershell.namespace: "on-screen-display"
    implicitWidth: upright ? (bar ? Style.slider.big + 40 : 72) : pill && !rows ? 300 : 340
    // one extra line per screen when the indicator lists several
    readonly property int rows: Osd.names.length
    implicitHeight: upright ? 280 : rows ? 54 + rows * 42 : pill ? 60 : 72
    Behavior on implicitHeight { enabled: win.open && !win.side; NumberAnimation { duration: Anim.ms(140); easing.type: Easing.OutCubic } }
    color: "transparent"
    mask: Region {}
    visible: fx.active

    Connections { target: Osd; function onSerialChanged() { win.open = true; hide.restart() } }
    Timer { id: hide; interval: 1000 * Config.get("osd.kvarts.seconds", 1.5); onTriggered: win.open = false }
    Fx { id: fx; target: card; shown: win.open; event: "osd"; edge: win.pos }

    // what a value is the level of; a text without a value speaks for itself
    readonly property string title: Osd.kind === "volume" ? I18n.tr("Volume") : Osd.kind === "brightness" ? I18n.tr("Brightness") : ""

    Surface {
        material: "notice"
        id: card
        anchors { fill: parent; margins: 6 }
        radius: win.upright || win.pill && !win.rows ? 99 : Theme.radius * matter.radius
        // said as one line: what it is and how much
        Accessible.role: Accessible.StatusBar
        Accessible.name: win.rows ? [Osd.text].concat(Osd.names.map((n, i) => n + " " + Math.round((Osd.levels[i] || 0) * 100) + " %")).join(", ")
                                  : [win.title, Osd.text].filter(x => x).join(" ")
        Icon { id: icon; visible: !win.upright; x: Theme.s3; y: win.rows ? 14 : (parent.height - height) / 2; size: 22; name: Osd.icon; color: Theme.inkBright }
        Item {
            visible: win.upright
            anchors { fill: parent; topMargin: Theme.s3; bottomMargin: win.bar ? Theme.s3 * 0.75 : Theme.s3 }
            Text {
                id: high
                anchors.horizontalCenter: parent.horizontalCenter
                text: Math.round(Osd.value * 100); color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fBody; font.weight: Font.Medium
            }
            TickRuler {
                id: pole
                anchors { top: high.bottom; topMargin: Theme.s2; bottom: win.bar ? parent.bottom : below.top; bottomMargin: win.bar ? 0 : Theme.s2; horizontalCenter: parent.horizontalCenter }
                vertical: true; up: true; width: win.bar ? tick + 12 : 24; tick: win.bar ? Style.slider.big : Style.slider.track
                track: Style.slider.line
                value: Math.min(1, Osd.value)
                Behavior on value { NumberAnimation { duration: Anim.ms(120); easing.type: Easing.OutCubic } }
            }
            // in the lit part, or over the mark while that is too short
            Icon {
                id: below
                readonly property bool inside: win.bar && pole.reached > size + Theme.s4
                anchors.horizontalCenter: parent.horizontalCenter; size: 20; name: Osd.icon
                y: !win.bar ? parent.height - height : inside ? parent.height - height - Theme.s3 * 0.75 : parent.height - pole.reached - height - Theme.s3
                color: inside ? Theme.on(pole.color) : Theme.inkBright
            }
        }
        // only words: the layout, the track
        Text {
            visible: !win.rows && Osd.value < 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap; text: Osd.text; textFormat: Text.PlainText
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Medium
        }
        // one value: a name, a number and a ruler
        Level {
            visible: !win.upright && !win.pill && !win.rows && Osd.value >= 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            title: win.title; label: Osd.text; value: Osd.value
        }
        ProgressBar {
            visible: !win.upright && win.pill && !win.rows && Osd.value >= 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: number.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            value: Math.min(1, Osd.value)
        }
        Text {
            id: number
            visible: !win.upright && win.pill && !win.rows && Osd.value >= 0
            anchors { right: parent.right; rightMargin: Theme.s4; verticalCenter: parent.verticalCenter }
            width: 40; horizontalAlignment: Text.AlignRight; text: Osd.text; textFormat: Text.PlainText
            color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fNote
        }
        // several screens: a title, then a name, a percentage and a ruler for each
        Column {
            visible: win.rows > 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; top: parent.top; topMargin: 14 }
            spacing: Theme.s2
            SectionLabel { text: Osd.text; implicitHeight: 22 }
            Repeater {
                model: Osd.names
                Level {
                    required property var modelData
                    required property int index
                    readonly property real level: Osd.levels[index] || 0
                    width: parent.width
                    title: modelData; label: Math.round(level * 100) + " %"; value: level
                }
            }
        }
    }

    component Level: Column {
        id: lv
        property string title: ""
        property string label: ""
        property real value: 0
        spacing: 0
        Item {
            width: parent.width; height: 16
            Text { anchors { left: parent.left; right: num.left; rightMargin: Theme.s2; verticalCenter: parent.verticalCenter } elide: Text.ElideRight
                   text: lv.title; textFormat: Text.PlainText; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
            Text { id: num; anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                   text: lv.label; textFormat: Text.PlainText; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
        }
        // the mark follows the value instead of jumping
        TickRuler {
            width: parent.width; height: 18; value: lv.value
            Behavior on value { NumberAnimation { duration: Anim.ms(120); easing.type: Easing.OutCubic } }
        }
    }
}
