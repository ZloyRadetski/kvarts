import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Days until a date. Without one of its own it counts to the New Year.
Item {
    id: root
    readonly property int cols: 11
    readonly property int rows: 8
    readonly property int minCols: 8
    readonly property int minRows: 6
    readonly property bool front: true
    property bool covered: false
    property var cfg: ({})
    property var store: null
    property date now: new Date()
    readonly property int year: now.getFullYear()
    // "2027-05-09"; "05-09" is every year
    readonly property var goal: {
        const m = /^\s*(?:(\d{4})-)?(\d{1,2})-(\d{1,2})\s*$/.exec(cfg.date || "")
        if (!m) return new Date(year + 1, 0, 1)
        const at = y => new Date(y, m[2] - 1, m[3])
        if (m[1]) return at(Number(m[1]))
        return days(at(year)) >= 0 ? at(year) : at(year + 1)
    }
    readonly property bool wrong: !!cfg.date && !/^\s*(\d{4}-)?(0?[1-9]|1[0-2])-(0?[1-9]|[12]\d|3[01])\s*$/.test(cfg.date)
    function days(d) { return Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(year, now.getMonth(), now.getDate())) / 86400000) }
    readonly property int remains: days(goal)
    // the scale runs from the day the date was set; that day is remembered with the widget
    readonly property string key: String(goal.getFullYear()) + "-" + goal.getMonth() + "-" + goal.getDate()
    property int whole: 0
    function begin() {
        if (!store) return
        if (store.data.key !== key || !store.data.since) store.set({ key: key, since: Date.now() })
        whole = Math.max(1, days(goal) + Math.max(0, -days(new Date(store.data.since))))
    }
    onStoreChanged: begin()
    onKeyChanged: begin()
    Timer { interval: 60000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getDate() !== root.now.getDate()) root.now = d } }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.cfg.title || (root.cfg.date ? I18n.tr("Countdown") : I18n.tr("New Year"))
        note: root.goal.toLocaleDateString(Qt.locale(I18n.lang), "dd.MM.yy")
        border.color: root.remains === 0 ? Theme.red : Theme.line
    }
    Figure {
        id: number
        anchors { left: parent.left; top: parent.top; bottom: scale.top; leftMargin: card.pad; topMargin: card.bodyY + 4; bottomMargin: 14 }
        width: parent.width - 2 * card.pad - unit.width - 12
        text: root.wrong ? "—" : root.remains === 0 ? I18n.tr("Today") : Math.abs(root.remains)
        color: root.remains === 0 ? Theme.redBright : Theme.inkBright
    }
    Text {
        id: unit
        x: number.x + number.inkWidth + 12
        y: number.y + (number.height + number.inkHeight) / 2 - baselineOffset
        width: Math.min(implicitWidth, 110); wrapMode: Text.WordWrap
        text: root.wrong ? I18n.tr("Date as 2027-05-09") : root.remains === 0 ? "" : root.remains > 0 ? I18n.trn("day", "days", root.remains) : I18n.trn("day ago", "days ago", -root.remains)
        color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
    }
    TickScale {
        id: scale
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        height: 12; major: 5; marked: root.remains > 0
        value: root.whole > 0 ? 1 - Math.max(0, root.remains) / root.whole : 0
    }
}
