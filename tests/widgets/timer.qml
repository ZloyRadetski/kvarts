import Quickshell
import QtQuick
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 400; implicitHeight: 300; Item { id: host; anchors.fill: parent } }
    QtObject { id: store; property var data: ({ watch: false, minutes: 5, since: 0, passed: 60000 }); signal reread(); function set(p) { data = Object.assign({}, data, p) } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Component.onCompleted: {
        const c = Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/packages/widgets/timer/Main.qml")
        const o = c.createObject(host, { width: 300, height: 180 })
        o.store = store
        check("old data is the timer's", o.passed === 60000 && o.watchPassed === 0)
        o.show(true); check("switching keeps the timer", o.passed === 60000 && store.data.passed === 60000)
        o.toggle(); check("stopwatch runs alone", o.watchSince > 0 && o.since === 0)
        o.show(false); o.toggle(); check("both run", o.since > 0 && o.watchSince > 0)
        o.reset(); check("reset timer only", o.since === 0 && o.passed === 0 && o.watchSince > 0)
        o.undo(); check("undo", o.since > 0 && o.passed === 60000)
        // an old file kept while the stopwatch was shown
        store.data = { watch: true, minutes: 5, since: 0, passed: 9000 }; store.reread()
        check("old stopwatch data", o.watchPassed === 9000 && o.passed === 0)
        o.keep(); store.reread(); check("round trip", o.watchPassed === 9000 && o.passed === 0)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
