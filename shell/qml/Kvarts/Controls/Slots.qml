import QtQuick

// A model for a Repeater whose number of items changes all the time, as the tiles in a row do while the window is pulled
// by its edge. A Repeater over a number destroys and makes all its items whenever the number changes; over this one it
// makes only those that were never there, and keeps them. The owner says how many are wanted (`wanted`), every item finds
// its own data by `index` and hides itself when there is none.
//     Repeater { model: Slots { wanted: row.cells.length } delegate: … }
ListModel {
    id: root
    property int wanted: 0
    function grow() { while (count < wanted) append({}) }
    onWantedChanged: grow()
    Component.onCompleted: grow()
}
