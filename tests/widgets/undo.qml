import Quickshell
import QtQuick
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 400; implicitHeight: 300; Item { id: host; anchors.fill: parent } }
    QtObject { id: store; property var data: ({}); signal reread(); function set(p) { data = Object.assign({}, data, p) } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    function widget(kind) { return Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/packages/widgets/" + kind + "/Main.qml").createObject(host, { width: 288, height: 288 }) }
    Component.onCompleted: {
        const names = () => store.data.tasks.map(t => t.t).join()
        store.data = { tasks: [{ t: "a", done: true }, { t: "b", done: false }, { t: "c", done: true }] }
        const todo = widget("todo"); todo.store = store
        todo.take_off(t => t.done, ""); todo.change(l => l.concat([{ t: "new", done: false }]))
        todo.undo(); check("cleared tasks come back, the new one stays", names() === "a,b,c,new")
        store.data = {}
        const counter = widget("counter"); counter.store = store
        counter.put(7); counter.action("reset"); counter.put(2); counter.put(counter.shown + counter.before)
        check("counter comes back with what was counted since", counter.shown === 9)
        store.data = { step: 3, passed: 1000 }
        const focus = widget("focus"); focus.store = store
        focus.reset(); focus.undo(); check("focus reset taken back", focus.step === 3 && focus.passed === 1000)
        focus.skip(); focus.undo(); check("skip taken back", focus.step === 3 && focus.passed === 1000)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
