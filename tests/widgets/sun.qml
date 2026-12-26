import Quickshell
import QtQuick
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 400; implicitHeight: 300; Item { id: host; anchors.fill: parent } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Component.onCompleted: {
        const o = Qt.createComponent("file://" + Quickshell.env("KVARTS_SRC") + "/packages/widgets/sun/Main.qml").createObject(host, { width: 336, height: 216 })
        o.cfg = { city: ["Asia/Tokyo"], latitude: 10, longitude: 10 }
        check("the chosen city", Math.abs(o.lat - 35.65) < 0.1 && Math.abs(o.lon - 139.74) < 0.1)
        o.cfg = { city: [], latitude: -33.5, longitude: 151 }
        check("a place of one's own, as kept before", o.lat === -33.5 && o.lon === 151)
        o.cfg = { city: [], latitude: 55.5, longitude: 37.5 }; o.system = ""
        check("with no place it asks", !o.known)
        o.system = "America/Argentina/Buenos_Aires"
        check("the time zone's city", o.known && o.lat < -34 && o.lon < -58)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
