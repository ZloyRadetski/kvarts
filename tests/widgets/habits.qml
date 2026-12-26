import Quickshell
import QtQuick
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 400; implicitHeight: 300; Item { id: host; anchors.fill: parent } }
    QtObject { id: store; property var data: ({}); signal reread(); function set(p) { data = Object.assign({}, data, p) } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Component.onCompleted: {
        const c = Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/packages/widgets/habits/Main.qml")
        const o = c.createObject(host, { width: 384, height: 216 })
        // a copy of a file in the old format
        const day = o.key(0), prev = o.key(1)
        const old = { marks: { "Run": {}, "Read": {}, "Dropped": {} } }
        old.marks.Run[day] = 1; old.marks.Run[prev] = 1; old.marks.Read[prev] = 1; old.marks.Dropped[day] = 1
        store.data = JSON.parse(JSON.stringify(old))
        o.cfg = { habits: ["Run", "Read"] }; o.store = store
        check("migrated", o.streak(0) === 2 && o.streak(1) === 1)
        check("old marks left as they were", JSON.stringify(store.data.marks) === JSON.stringify(old.marks))
        check("a habit not in the list is kept", Object.keys(store.data.days).length === 3)
        o.cfg = { habits: ["Jog", "Read"] }; check("rename keeps the days", o.streak(0) === 2)
        o.cfg = { habits: ["Read", "Jog"] }; check("reorder", o.streak(0) === 1 && o.streak(1) === 2)
        o.cfg = { habits: ["Read"] }; o.cfg = { habits: ["Read", "Jog"] }; check("removed and added again", o.streak(1) === 2)
        o.cfg = { habits: [] }; o.cfg = { habits: ["Read", "Jog"] }; check("list not yet read at start", o.streak(0) === 1 && o.streak(1) === 2)
        o.cfg = { habits: ["Read", "Jog", ""] }; o.cfg = { habits: ["Read", "Jog", "Dropped"] }; check("typed into a new row", o.streak(2) === 1)
        o.toggle(2, 0); check("a click is stored by id", o.streak(2) === 0 && !Object.keys(store.data.days[o.ids[2]]).length)
        const saved = JSON.stringify(store.data); store.reread(); check("second read changes nothing", JSON.stringify(store.data) === saved)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
