import QtQuick
import Kvarts 1.0

// One month as a grid of days; today is a white plate. The week starts where the language has it start.
Column {
    id: root
    property date month: new Date()      // any day of the month shown
    property date today: new Date()
    signal turned(int months)            // the wheel
    readonly property var loc: Qt.locale(I18n.lang)
    readonly property int first: loc.firstDayOfWeek      // 0 = Sunday
    readonly property int lead: (new Date(month.getFullYear(), month.getMonth(), 1).getDay() - first + 7) % 7
    readonly property real cell: Math.floor(width / 7)

    Row {
        x: (root.width - 7 * root.cell) / 2
        Repeater {
            model: 7
            Text {
                required property int index
                width: root.cell; height: 24
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                text: root.loc.dayName((root.first + index) % 7, Locale.ShortFormat)
                color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
                font.capitalization: Theme.caps; font.letterSpacing: Theme.track
            }
        }
    }
    Item {
        width: root.width; height: days.height
        Grid {
            id: days
            x: (parent.width - width) / 2
            columns: 7
            // always six weeks: the window keeps its size from month to month
            Repeater {
                model: 42
                Item {
                    id: day
                    required property int index
                    readonly property date date: new Date(root.month.getFullYear(), root.month.getMonth(), 1 - root.lead + index)
                    readonly property bool inMonth: date.getMonth() === root.month.getMonth()
                    readonly property bool isToday: date.toDateString() === root.today.toDateString()
                    readonly property bool weekend: date.getDay() === 0 || date.getDay() === 6
                    width: root.cell; height: Theme.itemH
                    Cut {
                        anchors.centerIn: parent; width: Theme.ctlH; height: Theme.ctlH; size: Theme.rCtl
                        fill: day.isToday ? Style.button.on.fill : Style.quiet.fill
                    }
                    Text {
                        anchors.centerIn: parent; text: day.date.getDate()
                        color: day.isToday ? Style.button.on.text : !day.inMonth ? Theme.faint : day.weekend ? Theme.dim : Theme.inkBright
                        opacity: day.inMonth || day.isToday ? 1 : 0.5
                        font.family: Theme.fontMono; font.pixelSize: Theme.fBody
                    }
                }
            }
        }
        MouseArea {
            anchors.fill: parent; acceptedButtons: Qt.NoButton
            property int turned: 0
            onWheel: w => {
                turned += w.angleDelta.y
                const steps = Math.trunc(turned / 120)
                if (steps) { turned -= steps * 120; root.turned(-steps) }
            }
        }
    }
}
