import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The indicator of the `osd` slot: draws what `Osd` says, for a moment, and takes no clicks
PanelWindow {
    id: win
    readonly property string pos: Config.get("osd.kvarts.position", "bottom")
    property bool open: false
    anchors.top: pos === "top"
    anchors.bottom: pos === "bottom"
    margins.top: 72
    margins.bottom: 96
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    implicitWidth: 340
    // one extra line per screen when the indicator lists several
    readonly property int rows: Osd.names.length
    implicitHeight: rows ? 54 + rows * 42 : 72
    Behavior on implicitHeight { enabled: win.open; NumberAnimation { duration: Anim.ms(140); easing.type: Easing.OutCubic } }
    color: "transparent"
    mask: Region {}
    visible: fx.active

    Connections { target: Osd; function onSerialChanged() { win.open = true; hide.restart() } }
    Timer { id: hide; interval: 1000 * Config.get("osd.kvarts.seconds", 1.5); onTriggered: win.open = false }
    Fx { id: fx; target: card; shown: win.open; event: "osd"; edge: win.pos }

    // what a value is the level of; a text without a value speaks for itself
    readonly property string title: Osd.kind === "volume" ? I18n.tr("Volume") : Osd.kind === "brightness" ? I18n.tr("Brightness") : ""

    Surface {
        id: card
        anchors { fill: parent; margins: 6 }
        // said as one line: what it is and how much
        Accessible.role: Accessible.StatusBar
        Accessible.name: win.rows ? [Osd.text].concat(Osd.names.map((n, i) => n + " " + Math.round((Osd.levels[i] || 0) * 100) + " %")).join(", ")
                                  : [win.title, Osd.text].filter(x => x).join(" ")
        Icon { id: icon; x: Theme.s3; y: win.rows ? 14 : (parent.height - height) / 2; size: 22; name: Osd.icon; color: Theme.inkBright }
        // only words: the layout, the track
        Text {
            visible: !win.rows && Osd.value < 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap; text: Osd.text; textFormat: Text.PlainText
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Medium
        }
        // one value: a name, a number and a ruler
        Level {
            visible: !win.rows && Osd.value >= 0
            anchors { left: icon.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            title: win.title; label: Osd.text; value: Osd.value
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
