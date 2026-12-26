import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Each digit of the time is a column: 8, 4, 2, 1 from the top. The lit ones add up to the digit.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 9
    readonly property int minCols: 7
    readonly property int minRows: 6
    property var cfg: ({})
    property bool covered: false
    property date now: new Date()
    readonly property bool seconds: cfg.seconds !== false
    readonly property bool digits: cfg.digits !== false
    readonly property color ink: cfg.color || Theme.inkBright
    readonly property string time: Qt.formatTime(now, seconds ? "HHmmss" : "HHmm")
    Timer {
        interval: root.seconds ? 1000 : 5000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true
        onTriggered: root.now = new Date()
    }
    WidgetCard { id: card; anchors.fill: parent }
    Item {
        id: field
        anchors { fill: parent; margins: card.pad }
        readonly property int count: root.time.length
        readonly property int lines: root.digits ? 5 : 4
        // between two pairs of digits there is half a cell more
        readonly property real pitch: Math.min(width / (count + (count / 2 - 1) * 0.5), height / lines)
        readonly property real cell: Math.floor(pitch * 0.78)
        readonly property real used: (count + (count / 2 - 1) * 0.5) * pitch - (pitch - cell)
        Repeater {
            model: field.count
            Item {
                id: digit
                required property int index
                readonly property int value: Number(root.time[index] || 0)
                // the most this place ever shows: 2, 9, 5, 9, 5, 9
                readonly property int most: index === 0 ? 2 : index % 2 === 0 ? 5 : 9
                x: (field.width - field.used) / 2 + (index + Math.floor(index / 2) * 0.5) * field.pitch
                y: (field.height - field.lines * field.pitch + field.pitch - field.cell) / 2
                Repeater {
                    model: 4
                    Cut {
                        required property int index
                        readonly property int bit: 8 >> index
                        visible: bit <= digit.most
                        y: index * field.pitch
                        width: field.cell; height: field.cell; size: Math.min(Theme.rTag, field.cell / 4)
                        fill: digit.value & bit ? root.ink : Theme.button; line: digit.value & bit ? root.ink : Theme.line
                    }
                }
                Text {
                    visible: root.digits
                    y: 4 * field.pitch; width: field.cell; height: field.cell
                    horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                    text: digit.value; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Math.max(8, field.cell * 0.5)
                }
            }
        }
    }
}
