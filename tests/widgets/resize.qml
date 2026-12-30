import Quickshell
import QtQuick
import Kvarts.Controls
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 400; implicitHeight: 300; ResizeGrips { id: grips; width: 200; height: 100 } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Component.onCompleted: {
        // Quickshell does not import from outside the folder of the test: the script is taken by its full path
        const WidgetGrid = Qt.createQmlObject('import QtQml; import "file://' + Quickshell.env("KVARTS_SRC") + '/shell/kvarts/modules/widgetGrid.js" as G; QtObject { function pulled(r, e, x, y, a, b, c, d) { return G.pulled(r, e, x, y, a, b, c, d) } }', grips)
        const r = Qt.rect(100, 100, 200, 150)
        const is = (q, x, y, w, h) => q.x === x && q.y === y && q.width === w && q.height === h
        check("a left edge leaves the right one", is(WidgetGrid.pulled(r, Qt.LeftEdge, -30, 50, 48, 48, 1000, 1000), 70, 100, 230, 150))
        check("a top left corner stops at the smallest size", is(WidgetGrid.pulled(r, Qt.LeftEdge | Qt.TopEdge, 500, 500, 48, 48, 1000, 1000), 252, 202, 48, 48))
        check("a bottom right corner stops at the largest size", is(WidgetGrid.pulled(r, Qt.RightEdge | Qt.BottomEdge, 900, 900, 48, 48, 600, 400), 100, 100, 600, 400))
        check("a moved widget keeps its size", is(WidgetGrid.pulled(r, 0, 30, 30, 48, 48, 1000, 1000), 100, 100, 200, 150))
        check("corners of a low thing leave its middle", grips.zoneCorner === 14 && grips.zoneSide === 6)
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
