import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The week as a strip; today is inverted. The wheel turns the weeks, a click comes back to this one.
Item {
    id: root
    readonly property int cols: 16
    readonly property int rows: 6
    readonly property int minCols: 11
    readonly property int minRows: 5
    readonly property bool front: true
    property bool covered: false
    property date today: new Date()
    property int away: 0
    readonly property var loc: Qt.locale(I18n.lang)
    readonly property date first: {
        const lead = (today.getDay() - loc.firstDayOfWeek + 7) % 7
        return new Date(today.getFullYear(), today.getMonth(), today.getDate() - lead + away * 7)
    }
    // ISO 8601: the week belongs to the year its Thursday is in
    function weekOf(d) {
        const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()))
        t.setUTCDate(t.getUTCDate() + 4 - (t.getUTCDay() || 7))
        return Math.ceil(((t - Date.UTC(t.getUTCFullYear(), 0, 1)) / 86400000 + 1) / 7)
    }
    Timer { interval: 60000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getDate() !== root.today.getDate()) root.today = d } }

    WidgetCard {
        id: card
        anchors.fill: parent
        readonly property date middle: new Date(root.first.getFullYear(), root.first.getMonth(), root.first.getDate() + 3)
        title: root.loc.standaloneMonthName(middle.getMonth()) + " " + middle.getFullYear()
        note: I18n.tr("W{n}", { n: root.weekOf(middle) })
    }
    Row {
        id: strip
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        Repeater {
            model: 7
            Cut {
                id: cell
                required property int index
                readonly property date day: new Date(root.first.getFullYear(), root.first.getMonth(), root.first.getDate() + index)
                readonly property bool now: day.toDateString() === root.today.toDateString()
                readonly property bool gone: day < root.today && !now
                readonly property bool weekend: day.getDay() === 0 || day.getDay() === 6
                width: strip.width / 7; height: strip.height
                size: Theme.rTile; fill: now ? Theme.accent : "transparent"
                Text {
                    id: name
                    anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 8 }
                    text: root.loc.dayName(cell.day.getDay(), Locale.ShortFormat)
                    color: cell.now ? Theme.paper : cell.weekend ? Theme.redBright : Theme.dim
                    font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.DemiBold; font.capitalization: Theme.caps; font.letterSpacing: Theme.track
                }
                Figure {
                    anchors { left: parent.left; right: parent.right; top: name.bottom; bottom: parent.bottom; margins: 8 }
                    text: cell.day.getDate(); sample: "00"; align: Qt.AlignHCenter
                    color: cell.now ? Theme.paper : cell.gone ? Theme.faint : Theme.inkBright
                }
            }
        }
    }
    Tip { item: turns; text: I18n.tr("The wheel turns the weeks; a click comes back"); hovered: turns.containsMouse }
    MouseArea {
        id: turns
        anchors.fill: parent; hoverEnabled: true
        property int turned: 0
        onClicked: root.away = 0
        onWheel: w => { turned += w.angleDelta.y; const s = Math.trunc(turned / 120); if (s) { turned -= s * 120; root.away -= s } }
    }
}
