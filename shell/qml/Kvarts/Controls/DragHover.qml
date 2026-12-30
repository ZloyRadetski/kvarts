import QtQuick

// "Hold what you are dragging over this, and it opens": anything dragged (a file, a picture, text; from
// any program) resting here for `delay` ms fires `triggered`, once per visit. It takes no drop itself:
// letting go does nothing and the source keeps its data, unless an `onDropped` handler of yours accepts.
//     DragHover { anchors.fill: parent; delay: 500; onTriggered: Windows.activate(id) }
// `containsDrag` says something is being dragged over it now — a HoverHandler does not see a drag.
// A drag the program draws itself reaches no DropArea: set `held` while its pointer is over this one.
// The innermost one wins: while the drag is on it, the ones around it do not contain the drag.
DropArea {
    id: root
    property int delay: 500
    property bool armed: true      // false: only `containsDrag`, nothing fires
    property bool held: false
    readonly property bool over: containsDrag || held
    signal triggered()

    onOverChanged: if (over && armed) timer.restart(); else timer.stop()
    onArmedChanged: if (!armed) timer.stop()
    onDropped: drop => { timer.stop(); drop.accepted = false }
    Timer { id: timer; interval: Math.max(0, root.delay); onTriggered: root.triggered() }
}
