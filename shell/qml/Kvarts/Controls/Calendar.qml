import QtQuick
import Kvarts 1.0

// One month as a grid of days; today is a white plate. With `picks` a day can be chosen: it is framed, `chose(date)` tells it.
// `dayHeight`: how high a week is.
// The week starts where the language has it start.
Column {
    id: root
    property date month: new Date()      // any day of the month shown
    property date today: new Date()
    property int dayHeight: Theme.itemH
    property bool picks: false
    property date picked: today
    signal chose(date day)
    signal turned(int months)            // the wheel
    readonly property var loc: Qt.locale(I18n.lang)
    readonly property string weekStart: Config.get("general.week_start", "auto")
    readonly property int first: weekStart === "monday" ? 1 : weekStart === "sunday" ? 0 : weekStart === "saturday" ? 6 : loc.firstDayOfWeek      // 0 = Sunday
    readonly property int lead: (new Date(month.getFullYear(), month.getMonth(), 1).getDay() - first + 7) % 7
    readonly property real cell: Math.floor(width / 7)

    // the keyboard goes to the chosen day, also when its month has only just been turned to
    function follow() {
        Qt.callLater(() => {
            for (const c of days.children) if (c.date && c.date.toDateString() === picked.toDateString()) { c.hit.forceActiveFocus(Qt.TabFocusReason); return }
        })
    }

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
                    readonly property alias hit: hit
                    required property int index
                    readonly property date date: new Date(root.month.getFullYear(), root.month.getMonth(), 1 - root.lead + index)
                    readonly property bool inMonth: date.getMonth() === root.month.getMonth()
                    readonly property bool isToday: date.toDateString() === root.today.toDateString()
                    readonly property bool weekend: date.getDay() === 0 || date.getDay() === 6
                    width: root.cell; height: root.dayHeight
                    readonly property bool isPicked: root.picks && !isToday && date.toDateString() === root.picked.toDateString()
                    Cut {
                        anchors.centerIn: parent; width: root.picks ? parent.width - Theme.s1 : Theme.ctlH; height: root.picks ? parent.height - Theme.s1 : Theme.ctlH; size: Theme.rCtl
                        fill: day.isToday ? Style.button.on.fill : day.isPicked ? Theme.raised : hit.pressed ? Style.quiet.press.fill : hit.hovered ? Style.quiet.hover.fill : Style.quiet.fill
                        line: day.isPicked ? Theme.inkBright : "transparent"
                    }
                    Text {
                        anchors.centerIn: parent; text: day.date.getDate()
                        color: day.isToday ? Style.button.on.text : !day.inMonth ? Theme.faint : day.weekend ? Theme.dim : Theme.inkBright
                        opacity: day.inMonth || day.isToday ? 1 : 0.5
                        font.family: Theme.fontMono; font.pixelSize: root.picks ? Theme.fRow : Theme.fBody; font.weight: root.picks ? Font.DemiBold : Font.Normal
                    }
                    // Tab stops at the chosen day alone, the arrows go on from there
                    HitArea {
                        id: hit
                        enabled: root.picks; visible: root.picks
                        anchors.fill: parent; least: 0
                        name: day.date.toLocaleDateString(root.loc, Locale.LongFormat)
                        activeFocusOnTab: root.picks && day.date.toDateString() === root.picked.toDateString()
                        onClicked: root.chose(day.date)
                        Keys.onPressed: e => {
                            const by = ({ [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -7, [Qt.Key_Down]: 7 })[e.key]
                            if (!by) return
                            e.accepted = true
                            root.chose(new Date(root.picked.getFullYear(), root.picked.getMonth(), root.picked.getDate() + by))
                            root.follow()
                        }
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
