import QtQuick
import Kvarts 1.0

// The body of a menu. When it opens its rows come in one after another, rising a little; a row that shows up later
// fades in, dropping into place.
// Only the rows' opacity and a Translate of their own are animated, never their `y`: the Column's own
// populate/add/move transitions get cut off when a row changes size while they run, and leave rows on top of
// each other. So do not bind the `opacity` of its direct children (put such an item into an Item of its own).
Column {
    id: root
    property int stagger: 24            // ms between two rows coming in
    property int rise: 10               // px they rise from
    width: parent ? parent.width : 0
    spacing: 6

    Component {
        id: enter
        SequentialAnimation {
            id: a
            property Item row
            property Translate shift
            property int wait: 0
            property real from: 10
            PropertyAction { target: a.row; property: "opacity"; value: 0 }
            PropertyAction { target: a.shift; property: "y"; value: a.from }
            PauseAnimation { duration: a.wait }
            ParallelAnimation {
                NumberAnimation { target: a.row; property: "opacity"; to: 1; duration: Anim.appear; easing.type: Easing.OutCubic }
                NumberAnimation { target: a.shift; property: "y"; to: 0; duration: Anim.ms(260); easing.type: Easing.OutCubic }
            }
            onFinished: { a.row.opacity = 1; a.shift.y = 0; a.destroy() }
        }
    }
    Component { id: translate; Translate {} }

    // per row: the Translate it is moved by (made on first need) and its running animation
    property var shifts: new Map()
    property var running: new Map()
    property var watched: new Set()
    function shiftOf(row) {
        let t = shifts.get(row)
        if (!t) {
            t = translate.createObject(row)
            row.transform = [t]
            shifts.set(row, t)
        }
        return t
    }
    function bring(row, wait, from) {
        if (!Anim.on) return
        const old = running.get(row)
        if (old) { old.stop(); old.destroy() }
        const a = enter.createObject(root, { row: row, shift: shiftOf(row), wait: wait, from: from })
        running.set(row, a)
        a.finished.connect(() => { if (running.get(row) === a) running.delete(row) })
        a.start()
    }
    // every row that is shown comes in, one after another
    function play() {
        let k = 0
        for (const row of root.children) {
            if (!row.visible || row.height <= 0) continue
            bring(row, Anim.ms(Math.min(k, 14) * root.stagger), root.rise)
            k++
        }
    }
    // a row shown later drops into place
    function watch() {
        for (const row of root.children) {
            if (watched.has(row)) continue
            watched.add(row)
            row.visibleChanged.connect(() => { if (row.visible && root.ready) root.bring(row, 0, -6) })
        }
    }
    property bool ready: false
    onChildrenChanged: watch()
    Component.onCompleted: { watch(); play(); ready = true }
}
