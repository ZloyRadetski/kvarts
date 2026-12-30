import Quickshell
import QtQuick
ShellRoot {
    FloatingWindow { visible: true; implicitWidth: 100; implicitHeight: 100; Item { id: at } }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Component.onCompleted: {
        // Quickshell does not import from outside the folder of the test: the script is taken by its full path
        const G = Qt.createQmlObject('import QtQml; import "file://' + Quickshell.env("KVARTS_SRC") + '/shell/kvarts/modules/widgetGrid.js" as G; QtObject { function geometry(a, b, c, d, e) { return G.geometry(a, b, c, d, e) } function landing(g, r, e, o, a, b) { return G.landing(g, r, e, o, a, b) } function anchored(g, r) { return G.anchored(g, r.x, r.y, r.width, r.height) } function place(g, e) { return G.place(g, e) } }', at)
        // a panel of 60 px at the bottom: the grid starts 8 px from the left side and 6 px from the top
        const g = G.geometry(1600, 900, "bottom", 60, 24)
        const is = (q, x, y, w, h) => q.x === x && q.y === y && q.width === w && q.height === h
        const move = (x, y, others) => G.landing(g, Qt.rect(x, y, 192, 96), 0, others || [])
        check("a widget sticks to the sides of the screen", is(move(12, -10), 0, 0, 192, 96) && is(move(1420, 740), 1408, 744, 192, 96))
        check("and leaves them when pulled further", move(-40, 300).x === -40 && move(40, 300).x === 32)
        const flush = Qt.rect(0, 312, 192, 96)
        check("it sticks to the side of a widget next to it", move(200, 320, [flush]).x === 192 && move(200, 320, [flush]).y === 312)
        check("but not to the side of one far away", move(200, 600, [flush]).x === 200)
        check("a pulled side sticks and the other stays", is(G.landing(g, Qt.rect(400, 300, 1190, 96), Qt.RightEdge, [], 48, 48), 400, 300, 1200, 96)
              && is(G.landing(g, Qt.rect(6, 300, 394, 96), Qt.LeftEdge, [], 48, 48), 0, 300, 400, 96))
        check("pulled a little further it goes past the line", is(G.landing(g, Qt.rect(400, 300, 1214, 96), Qt.RightEdge, [], 48, 48), 400, 300, 1224, 96)
              && is(G.landing(g, Qt.rect(-12, 300, 412, 96), Qt.LeftEdge, [], 48, 48), -8, 300, 408, 96))
        check("but not below the smallest size", G.landing(g, Qt.rect(1570, 300, 40, 96), Qt.RightEdge, [], 48, 48).width === 48)
        // the other screen's grid starts elsewhere; what stuck stays stuck
        const h = G.geometry(1366, 768, "bottom", 60, 24)
        const there = r => G.place(h, G.anchored(g, r))
        check("flush stays flush on another screen", there(Qt.rect(0, 0, 192, 96)).x === 0 && there(Qt.rect(0, 0, 192, 96)).y === 0
              && there(Qt.rect(1408, 744, 192, 96)).x === 1366 - 192 && there(Qt.rect(1408, 744, 192, 96)).y === 708 - 96)
        check("so does a widget stuck to one that is flush", there(Qt.rect(192, 312, 192, 96)).x === 192)
        const same = r => { const p = G.place(g, G.anchored(g, r)); return p.x === r.x && p.y === r.y && p.w === r.width && p.h === r.height }
        check("a place comes back as it was stored", [Qt.rect(0, 0, 192, 96), Qt.rect(32, 30, 192, 96), Qt.rect(704, 390, 192, 96), Qt.rect(197, 311, 201, 101), Qt.rect(-100, 744, 192, 96)].every(same))
        const old = { ax: "left", ay: "bottom", cx: 1, cy: 2, cw: 8, ch: 4 }
        check("an old place is where it was", is(Qt.rect(G.place(g, old).x, G.place(g, old).y, G.place(g, old).w, G.place(g, old).h), 32, 684, 192, 96))
        quit.start()
    }
    Timer { id: quit; interval: 100; onTriggered: Qt.quit() }
}
