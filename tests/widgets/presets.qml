import Quickshell
import Kvarts 1.0
import QtQuick
ShellRoot {
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    function make() { return Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/shell/kvarts/modules/Presets.qml").createObject(this) }
    FloatingWindow { visible: true; implicitWidth: 100; implicitHeight: 100 }
    Component.onCompleted: {
        const s = { name: "T-1" }
        let p = make()
        const start = p.current(s)["wallpaper.path"]
        const apply = path => { const changes = p.remember([s], { "wallpaper.path": path }); Config.values = { wallpaper: { path: path } }; return changes }
        check("applying keeps what was there", apply("/one") && p.past.length === 1)
        check("the same again changes nothing", !apply("/one") && p.past.length === 1)
        apply("/two")
        p = make()                      // the page was closed and opened again
        check("kept on disk", p.past.length === 2)
        check("back one, then back to the start", p.takePast()[0].values["wallpaper.path"] === "/one" && p.takePast()[0].values["wallpaper.path"] === start)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
