import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A countdown (the wheel over the digits sets the minutes) and a stopwatch, each with a time of its own. Times are
// kept as moments of the clock, so they go on while the shell restarts.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 7
    readonly property int minCols: 11
    readonly property int minRows: 6
    readonly property bool front: true
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ watch: false, minutes: 10, since: Date.now() - 210000, passed: 0 })

    property bool watch: false      // stopwatch instead of countdown
    property int minutes: 10
    property double since: 0        // the countdown: when it was started, ms; 0 while it stands
    property double passed: 0       // ms counted before that
    property double watchSince: 0   // the same for the stopwatch
    property double watchPassed: 0
    property double now: Date.now()
    function counted(before, from) { return before + (from > 0 ? Math.max(0, now - from) : 0) }
    readonly property double run: counted(passed, since)
    readonly property double watchRun: counted(watchPassed, watchSince)
    readonly property bool going: watch ? watchSince > 0 : since > 0
    readonly property double shown: watch ? watchRun : Math.max(0, minutes * 60000 - run)
    readonly property bool rang: run >= minutes * 60000

    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() {
        if (!store) return
        const d = store.data
        // one time for both was kept once: it is the one of the mode that was shown
        const one = d.watchSince === undefined && d.watchPassed === undefined && !!d.watch
        watch = !!d.watch; minutes = d.minutes || 10; now = Date.now()
        passed = one ? 0 : d.passed || 0; since = one ? 0 : d.since || 0
        watchPassed = one ? d.passed || 0 : d.watchPassed || 0; watchSince = one ? d.since || 0 : d.watchSince || 0
    }
    function keep() { if (store) store.set({ watch: watch, minutes: minutes, since: since, passed: passed, watchSince: watchSince, watchPassed: watchPassed }) }
    function toggle() {
        now = Date.now()
        if (watch) {
            if (watchSince > 0) { watchPassed = watchRun; watchSince = 0 } else watchSince = now
        } else if (since > 0) { passed = run; since = 0 }
        else { if (rang) passed = 0; since = now }
        keep()
    }
    property var before: null       // what Reset took away: { watch, since, passed }
    function reset() {
        const was = { watch: watch, since: watch ? watchSince : since, passed: watch ? watchPassed : passed }
        if (watch) { watchSince = 0; watchPassed = 0 } else { since = 0; passed = 0 }
        keep()
        if (was.since > 0 || was.passed > 0) {
            before = was
            notice.say(watch ? I18n.tr("Stopwatch reset") : I18n.tr("Timer reset"), I18n.tr("Undo"))
        }
    }
    function undo() {
        const b = before
        if (!b) return
        before = null
        now = Date.now()
        if (b.watch) { watchSince = b.since; watchPassed = b.passed } else { since = b.since; passed = b.passed }
        keep()
    }
    function show(w) { if (watch !== w) { watch = w; now = Date.now(); keep() } }
    function text(ms) {
        const s = watch ? Math.floor(ms / 1000) : Math.ceil(ms / 1000)
        const two = n => String(n).padStart(2, "0")
        return (s >= 3600 ? Math.floor(s / 3600) + ":" : "") + two(Math.floor(s / 60) % 60) + ":" + two(s % 60)
    }
    property bool covered: false
    Timer {
        // the countdown rings also while the stopwatch is looked at
        interval: root.covered || (root.watch && root.watchSince === 0) ? 1000 : 500; repeat: true; running: (root.since > 0 || root.watch && root.watchSince > 0) && root.visible
        onTriggered: {
            root.now = Date.now()
            if (root.since === 0 || !root.rang) return
            root.passed = root.minutes * 60000; root.since = 0; root.keep()
            Shell.notify(I18n.tr("Time is up"), I18n.tr("{n} min", { n: root.minutes }), "alarm-symbolic")
        }
    }

    WidgetCard { anchors.fill: parent; border.color: !root.watch && root.rang ? Theme.red : Theme.line }

    Segmented {
        id: modes
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
        height: Theme.ctlH
        options: [{ id: "timer", text: I18n.tr("Timer") }, { id: "watch", text: I18n.tr("Stopwatch") }]
        current: root.watch ? "watch" : "timer"
        onPicked: id => root.show(id === "watch")
    }
    // what is left of the countdown; for the stopwatch, the minute that runs
    TickScale {
        id: scale
        anchors { left: parent.left; right: parent.right; bottom: buttons.top; leftMargin: 16; rightMargin: 16; bottomMargin: 10 }
        height: 8; marked: root.going
        value: root.watch ? (root.watchRun % 60000) / 60000 : root.shown / (root.minutes * 60000)
    }
    Figure {
        anchors { left: parent.left; right: parent.right; top: modes.bottom; bottom: scale.top; leftMargin: 16; rightMargin: 16; topMargin: 12; bottomMargin: 12 }
        text: root.text(root.shown); sample: text.replace(/\d/g, "0"); align: Qt.AlignHCenter
        color: !root.watch && root.rang ? Theme.redBright : Theme.inkBright
        MouseArea {
            id: digits
            anchors.fill: parent
            acceptedButtons: Qt.NoButton
            property int turned: 0
            // the wheel is a gesture nobody sees: its words are in the tip
            hoverEnabled: true
            Loader { id: hint; active: !root.watch && root.since === 0; sourceComponent: Tip { item: digits; text: I18n.tr("The wheel sets the minutes"); hovered: digits.containsMouse } }
            onWheel: w => {
                if (root.watch || root.since > 0) return
                turned += w.angleDelta.y
                const steps = Math.trunc(turned / 120)
                if (!steps) return
                turned -= steps * 120
                root.minutes = Math.max(1, Math.min(600, root.minutes + steps)); root.keep()
            }
        }
    }
    Row {
        id: buttons
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 12 }
        spacing: 6
        TextButton { text: root.going ? I18n.tr("Pause") : I18n.tr("Start"); on: !root.going; onClicked: root.toggle() }
        TextButton { text: I18n.tr("Reset"); onClicked: root.reset() }
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 6 }
        onActed: root.undo()
    }
}
