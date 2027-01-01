import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Other places under one another. The hours of each strip are lined up: the red column is now everywhere, and the
// bright squares are the working hours there, so a common hour is seen at once.
Item {
    id: root
    readonly property int cols: 16
    readonly property int rows: 9
    readonly property int minCols: 12
    readonly property int minRows: 7
    readonly property bool front: true
    property bool covered: false
    property var cfg: ({})
    property date now: new Date()
    readonly property var zones: cfg.zones || ["Europe/London", "America/New_York", "Asia/Tokyo"]
    readonly property int back: 6                 // hours shown before now
    Timer {
        interval: 15000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true
        onTriggered: { const d = new Date(); if (d.getMinutes() !== root.now.getMinutes() || d.getHours() !== root.now.getHours()) root.now = d }
    }

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("World time"); note: root.now.toLocaleTimeString(Qt.locale(I18n.lang), "HH:mm") }
    Column {
        id: list
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        Repeater {
            model: root.zones
            Item {
                id: row
                required property string modelData
                readonly property var there: TimeZones.time(modelData, root.now)
                readonly property int hour: there ? there.getHours() : 0
                readonly property int shift: there ? Math.round((Date.UTC(there.getFullYear(), there.getMonth(), there.getDate()) - Date.UTC(root.now.getFullYear(), root.now.getMonth(), root.now.getDate())) / 86400000) : 0
                width: list.width; height: list.height / Math.max(1, root.zones.length)
                Text {
                    id: time
                    anchors { right: parent.right; bottom: strip.top; bottomMargin: 4 }
                    text: row.there ? row.there.toLocaleTimeString(Qt.locale(I18n.lang), "HH:mm") : "—"
                    color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fRow
                }
                Text {
                    anchors { left: parent.left; right: time.left; rightMargin: 8; baseline: time.baseline }
                    elide: Text.ElideRight
                    text: TimeZones.city(row.modelData) + (row.shift > 0 ? "  +1" : row.shift < 0 ? "  −1" : "")
                    color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                CellGrid {
                    id: strip
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 4 }
                    height: Math.min(Math.floor((width + gap) / 24 - gap), parent.height - time.height - 8)
                    count: 24; columns: 24; mark: root.back
                    levels: Array.from({ length: 24 }, (_, i) => {
                        const h = (row.hour - root.back + i + 24) % 24
                        return h >= 9 && h < 18 ? 0.9 : h >= 7 && h < 23 ? 0.3 : 0
                    })
                }
            }
        }
    }
    Text {
        anchors.centerIn: list; visible: root.zones.length === 0
        text: I18n.tr("Add places in the widget's settings"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
    }
}
