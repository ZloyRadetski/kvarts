import QtQuick
import Quickshell
import Kvarts 1.0
import Kvarts.Controls 1.0

// The day as a ring that fills up. The hours it runs from and to are in the settings: a whole day or a working one.
Item {
    id: root
    readonly property int cols: 9
    readonly property int rows: 11
    readonly property int minCols: 7
    readonly property int minRows: 8
    readonly property bool front: true
    property bool covered: false
    property var cfg: ({})
    property date now: new Date()
    readonly property int from: cfg.from ?? 0
    readonly property int to: Math.max(from + 1, cfg.to ?? 24)
    readonly property real hour: now.getHours() + now.getMinutes() / 60
    readonly property real gone: Math.max(0, Math.min(1, (hour - from) / (to - from)))
    readonly property int remains: Math.round((to - Math.max(from, Math.min(to, hour))) * 60)     // minutes
    // ticks on the minute itself, so the face is never late; asleep while nothing of it is seen
    SystemClock {
        precision: SystemClock.Minutes
        enabled: root.visible && !root.covered
        onDateChanged: root.now = date
    }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.to - root.from === 24 ? I18n.tr("Day") : I18n.tr("Working day")
        note: root.from + "–" + root.to
    }
    Item {
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top; margins: card.pad; topMargin: card.bodyY; bottomMargin: 8 }
        TickRing {
            id: ring
            anchors.centerIn: parent
            width: Math.min(parent.width, parent.height); height: width
            count: 72; length: width * 0.09; value: root.gone; marked: root.gone < 1
        }
        Figure {
            anchors.centerIn: parent
            width: ring.width * 0.46; height: ring.width * 0.24
            text: Math.floor(root.gone * 100); sample: "00"; align: Qt.AlignHCenter
        }
        Text {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.verticalCenter; topMargin: ring.width * 0.16 }
            text: "%"; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
        }
    }
    Text {
        id: foot
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: card.pad - 2 }
        text: root.remains <= 0 ? I18n.tr("Over") : I18n.tr("{h} h {m} min left", { h: Math.floor(root.remains / 60), m: root.remains % 60 })
        color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
    }
}
