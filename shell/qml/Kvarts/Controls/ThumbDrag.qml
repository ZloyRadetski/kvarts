import QtQuick

// The pointer half of a thing that is clicked, or taken and pulled sideways: the knob of a switch, the plate of
// Segmented. The way is measured in `along`, which must stay still while the thing is pulled.
//     ThumbDrag { anchors.fill: parent; along: root; onTapped: …; onPulled: offset = to - from
//                 onDropped: … choose by the offset; onSettled: offset = 0 }
// `dragging` is false again before `settled`, so a Behavior on the offset that is off while dragging glides it home.
MouseArea {
    id: root
    property Item along: parent
    property bool dragging: false
    property bool swiped: false           // this press became a drag, so it is no click
    property real from: 0                 // where it was pressed, in `along`
    property real to: 0                   // where the pointer is now
    signal tapped()
    signal pulled()                       // moved while dragging
    signal dropped()                      // let go after a drag, still `dragging`
    signal settled()                      // the drag is over, chosen or taken away
    function end() { dragging = false; settled() }
    preventStealing: dragging             // a list must not start scrolling in the middle of it
    onPressed: mouse => { swiped = false; from = to = mapToItem(along, mouse.x, mouse.y).x }
    onPositionChanged: mouse => {
        if (!pressed) return
        to = mapToItem(along, mouse.x, mouse.y).x
        if (!swiped && Math.abs(to - from) < 4) return
        swiped = dragging = true
        pulled()
    }
    onReleased: if (dragging) { dropped(); end() }
    onCanceled: if (dragging) end()
    onClicked: if (!swiped) tapped()
}
