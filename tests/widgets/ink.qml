import Quickshell
import QtQuick
ShellRoot {
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    FloatingWindow { visible: true; implicitWidth: 100; implicitHeight: 100; Item { id: host } }
    Component.onCompleted: {
        const d = Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/shell/kvarts/modules/WidgetColors.qml").createObject(host, { area: Qt.size(640, 320) })
        check("light text while the wallpaper is not known", !d.brightAt(Qt.rect(0, 0, 640, 320)))
        const tones = []
        for (let j = 0; j < 32; j++) for (let i = 0; i < 32; i++) tones.push(i < 16 ? 10 : 240)
        // as wide as the screen's shape: nothing is cut
        d.palette = { tones: tones, size: [200, 100] }
        check("dark side", !d.brightAt(Qt.rect(20, 20, 200, 100)))
        check("light side", d.brightAt(Qt.rect(400, 20, 200, 100)))
        // twice as wide as the screen: only its middle is seen, the border stays in the middle
        d.palette = { tones: tones, size: [400, 100] }
        check("a cut picture", !d.brightAt(Qt.rect(0, 0, 300, 320)) && d.brightAt(Qt.rect(340, 0, 300, 320)))
        check("the two inks differ", d.light(d.lightInk) > d.light(d.darkInk))
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
