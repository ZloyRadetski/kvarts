import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Rounds of work with breaks between them and a longer break after the last. Like the timer it keeps moments of the
// clock, so it goes on while the shell restarts.
Item {
    id: root
    readonly property int cols: 11
    readonly property int rows: 13
    readonly property int minCols: 10
    readonly property int minRows: 11
    readonly property bool front: true
    property var cfg: ({})
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ step: 0, since: Date.now() - 480000, passed: 0, today: 2, day: Qt.formatDate(new Date(), "yyyy-MM-dd") })
    property bool covered: false

    readonly property int rounds: cfg.rounds ?? 4
    property int step: 0                 // even = work, odd = the break after it
    property double since: 0             // when it was started, ms; 0 while it stands
    property double passed: 0            // ms counted before that
    property double now: Date.now()
    property int today: 0                // rounds finished on `day`
    property string day: ""
    readonly property bool rest: step % 2 === 1
    readonly property int round: Math.floor(step / 2)
    readonly property bool longRest: rest && round >= rounds - 1
    readonly property double whole: 60000 * (longRest ? cfg.long ?? 15 : rest ? cfg.pause ?? 5 : cfg.work ?? 25)
    readonly property double remains: Math.max(0, whole - passed - (since > 0 ? Math.max(0, now - since) : 0))
    readonly property string dateNow: Qt.formatDate(new Date(now), "yyyy-MM-dd")
    readonly property int finished: day === dateNow ? today : 0

    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() {
        if (!store) return
        const d = store.data
        step = d.step || 0; passed = d.passed || 0; today = d.today || 0; day = d.day || ""; now = Date.now(); since = d.since || 0
    }
    function keep() { if (store) store.set({ step: step, since: since, passed: passed, today: today, day: day }) }
    function toggle() {
        now = Date.now()
        if (since > 0) { passed += Math.max(0, now - since); since = 0 } else since = now
        keep()
    }
    function next(run) {
        step = step + 1 >= rounds * 2 ? 0 : step + 1
        passed = 0; now = Date.now(); since = run ? now : 0
        keep()
    }
    // Skip and reset lose the progress of a round: both can be taken back
    property var before: null        // { step, since, passed }
    function offer(words) {
        before = { step: step, since: since, passed: passed }
        notice.say(words, I18n.tr("Undo"))
    }
    function skip() { offer(I18n.tr("Skipped")); next(since > 0) }
    function reset() {
        if (!step && !since && !passed) return
        offer(I18n.tr("Focus reset"))
        step = 0; passed = 0; since = 0; keep()
    }
    function undo() {
        const b = before
        if (!b) return
        before = null
        now = Date.now(); step = b.step; passed = b.passed; since = b.since
        keep()
    }
    Timer {
        interval: root.visible && !root.covered ? 500 : 1000; repeat: true; running: root.since > 0
        onTriggered: {
            root.now = Date.now()
            if (root.remains > 0) return
            if (!root.rest) { root.today = root.finished + 1; root.day = root.dateNow }
            const was = root.rest
            root.next(root.cfg.auto !== false)
            Shell.notify(was ? I18n.tr("Back to work") : I18n.tr("Time for a break"),
                         I18n.tr("Round {n} of {all}", { n: root.round + 1, all: root.rounds }), "alarm-symbolic")
        }
    }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.longRest ? I18n.tr("Long break") : root.rest ? I18n.tr("Break") : I18n.tr("Focus")
        note: I18n.tr("{n} today", { n: root.finished })
    }
    Item {
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: buttons.top; margins: card.pad; topMargin: card.bodyY; bottomMargin: 12 }
        TickRing {
            id: ring
            anchors.centerIn: parent
            width: Math.min(parent.width, parent.height); height: width
            count: 60; length: width * 0.07
            value: root.whole > 0 ? root.remains / root.whole : 0
            color: root.rest ? Theme.gold : Theme.accent; marked: root.since > 0
        }
        Figure {
            readonly property int s: Math.ceil(root.remains / 1000)
            anchors.centerIn: parent
            width: ring.width * 0.62; height: ring.width * 0.2
            text: String(Math.floor(s / 60)).padStart(2, "0") + ":" + String(s % 60).padStart(2, "0"); sample: "00:00"; align: Qt.AlignHCenter
            color: root.since > 0 ? Theme.inkBright : Theme.ink
        }
        Row {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.verticalCenter; topMargin: ring.width * 0.18 }
            spacing: 5
            Repeater {
                model: root.rounds
                Rectangle {     // own: the mark of a round
                    required property int index
                    readonly property bool done: index < root.round || (index === root.round && root.rest)
                    width: 8; height: 8
                    color: done ? Theme.accent : "transparent"
                    border.width: 1; border.color: done ? Theme.accent : index === root.round ? Theme.inkBright : Theme.faint
                }
            }
        }
    }
    Row {
        id: buttons
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: card.pad }
        spacing: 6
        TextButton { text: root.since > 0 ? I18n.tr("Pause") : I18n.tr("Start"); on: root.since === 0; onClicked: root.toggle() }
        TextButton { text: I18n.tr("Skip"); onClicked: root.skip() }
        TextButton {
            implicitWidth: Theme.ctlH + 6; tip: I18n.tr("Reset"); onClicked: root.reset()
            Icon { anchors.centerIn: parent; name: "view-refresh-symbolic"; size: 14; color: Theme.inkBright }
        }
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 6 }
        onActed: root.undo()
    }
}
