import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// One number of the machine on a scale open at the bottom. Above the limit the number is red.
Item {
    id: root
    readonly property int cols: 9
    readonly property int rows: 9
    readonly property int minCols: 6
    readonly property int minRows: 6
    property var cfg: ({})
    property bool covered: false
    readonly property string what: cfg.what || "cpu"
    readonly property bool heat: what === "temperature"
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property var load: preview ? ({ cpu: 0.34, temperature: 48, memory: 0.46, disk: 0.58 }) : SystemLoad
    readonly property bool known: !heat || load.temperature > 0
    readonly property real value: heat ? load.temperature / 100 : what === "memory" ? load.memory : what === "disk" ? load.disk : load.cpu
    readonly property bool high: known && Math.round(value * 100) >= (cfg.limit ?? 90)

    // the machine is asked only while somebody sees the answer
    readonly property bool seen: visible && !covered && !preview
    property bool watching: false
    function sync() {
        if (seen === watching) return
        watching = seen
        if (seen) SystemLoad.watch(); else SystemLoad.unwatch()
    }
    onSeenChanged: sync()
    Component.onCompleted: sync()
    Component.onDestruction: if (watching) SystemLoad.unwatch()

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.heat ? I18n.tr("Heat") : root.what === "memory" ? I18n.tr("Memory") : root.what === "disk" ? I18n.tr("Disk") : I18n.tr("Processor")
    }
    Item {
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        TickRing {
            id: ring
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top }
            // the open part at the bottom is a seventh of the height: the scale may be that much larger
            width: Math.min(parent.width, parent.height * 1.13); height: width
            from: 135; sweep: 270; count: 55; major: 9; length: width * 0.08
            value: root.value; majorColor: Theme.faint
            color: root.high ? Theme.red : Theme.accent
        }
        Figure {
            anchors.centerIn: ring
            width: ring.width * 0.5; height: ring.width * 0.24
            text: root.known ? Math.round(root.value * 100) : "—"; sample: "88"; align: Qt.AlignHCenter
            color: root.high ? Theme.redBright : Theme.inkBright
        }
        Text {
            anchors { horizontalCenter: ring.horizontalCenter; top: ring.verticalCenter; topMargin: ring.width * 0.2 }
            text: root.heat ? "°C" : "%"; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Math.max(Theme.fLabel, ring.width * 0.08)
        }
    }
}
