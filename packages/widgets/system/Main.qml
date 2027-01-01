import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The processor in large with its last two minutes, then memory and the disk with the home folder as scales.
Item {
    id: root
    readonly property int cols: 13
    readonly property int rows: 11
    readonly property int minCols: 10
    readonly property int minRows: 6
    readonly property bool front: true
    property bool covered: false
    readonly property bool tall: height >= 9 * 24        // room for the large figure and the graph

    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property bool seen: visible && !covered && !preview
    property bool watching: false
    function sync() {
        if (seen && !watching) { watching = true; SystemLoad.watch() }
        else if (!seen && watching) { watching = false; SystemLoad.unwatch() }
    }
    onSeenChanged: sync()
    readonly property var load: preview ? ({ cpu: 0.34, temperature: 48, memory: 0.46, memoryUsed: 7.4e9, memoryTotal: 16.4e9, disk: 0.58, uptime: 12000,
        cpuHistory: Array.from({ length: 60 }, (_, i) => 0.3 + 0.16 * Math.sin(i / 6) + 0.09 * Math.sin(i / 1.9)) }) : SystemLoad
    Component.onCompleted: sync()
    Component.onDestruction: if (watching) SystemLoad.unwatch()
    function gb(b) { return (b / 1073741824).toFixed(b < 107374182400 ? 1 : 0) }
    function up(s) {
        const d = Math.floor(s / 86400), h = Math.floor(s / 3600) % 24, m = Math.floor(s / 60) % 60
        return d > 0 ? I18n.tr("{d} d {h} h", { d: d, h: h }) : I18n.tr("{h} h {m} min", { h: h, m: m })
    }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.tall ? I18n.tr("System") : ""
        note: root.load.uptime > 0 ? root.up(root.load.uptime) : ""
    }
    Item {
        id: top
        visible: root.tall
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: bars.top; margins: card.pad; topMargin: card.bodyY + 4; bottomMargin: 14 }
        Figure {
            id: figure
            width: Math.min(parent.width * 0.36, parent.height * 1.3); height: parent.height - under.height - 8
            text: Math.round(root.load.cpu * 100); sample: "00"
            color: root.load.cpu > 0.9 ? Theme.redBright : Theme.inkBright
        }
        Text {
            id: under
            anchors.bottom: parent.bottom
            text: "CPU %" + (root.load.temperature > 0 ? "  " + Math.round(root.load.temperature) + "°" : "")
            color: root.load.temperature > 85 ? Theme.redBright : Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
        }
        SpeedGraph {
            anchors { left: figure.right; leftMargin: 16; right: parent.right; top: parent.top; bottom: parent.bottom }
            samples: root.covered ? [] : root.load.cpuHistory; limit: 1
        }
    }
    Column {
        id: bars
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        spacing: 10
        Repeater {
            model: (root.tall ? [] : [{ name: I18n.tr("Processor"), key: "cpu" }]).concat([{ name: I18n.tr("Memory"), key: "memory" }, { name: I18n.tr("Disk"), key: "disk" }])
            Column {
                id: bar
                required property var modelData
                readonly property real at: root.load[modelData.key]
                width: bars.width
                spacing: 5
                Item {
                    width: parent.width; height: label.height
                    Text { id: label; width: parent.width - amount.width - 8; elide: Text.ElideRight; text: bar.modelData.name; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
                    Text {
                        id: amount
                        anchors.right: parent.right
                        text: bar.modelData.key === "memory" && root.load.memoryTotal > 0
                            ? I18n.tr("{used} / {all} GB", { used: root.gb(root.load.memoryUsed), all: root.gb(root.load.memoryTotal) }) : Math.round(bar.at * 100) + "%"
                        color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                    }
                }
                TickScale { width: parent.width; height: 10; value: bar.at; color: bar.at > 0.9 ? Theme.red : Theme.accent }
            }
        }
    }
}
