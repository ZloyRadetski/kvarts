import QtQuick
import Kvarts 1.0

// The "chosen" plate of a row or grid of buttons: one plate that glides to the chosen item instead of each item
// switching its own background. Items above it must have a transparent background; or the plate lies above the items and
// carries the words of the chosen one as its children (Segmented), so that they travel with it.
//     SlidePlate { host: row; item: tiles.count > win.current ? tiles.itemAt(win.current) : null }
// (`count` is needed: itemAt() does not notify, so without it the plate stays hidden until the choice changes)
// `host` is the item the plate lives in (the same coordinates as `item`'s parent chain); `item: null` hides it.
Surface {
    id: root
    property Item host: parent
    property Item item: null
    property bool snap: false            // jump instead of gliding
    // sideways it moves like a drop: the edge in front arrives first, the one behind catches up
    property bool drop: false
    readonly property bool moving: front.running || back.running || home.running
    // taken by the hand: `pull` is how far it is carried from its place. Set `taken` first, and clear it before
    // giving `pull` back, so that it follows the hand at once and glides home.
    property bool taken: false
    property real pull: 0
    Behavior on pull { enabled: !root.taken; NumberAnimation { id: home; duration: Anim.change; easing.type: Easing.OutCubic } }
    property real slid: at.x
    // the first place is taken at once: the row is laid out in several steps
    property bool placed: false
    readonly property bool glides: placed && !snap
    Timer { interval: 80; running: root.visible && !root.placed; onTriggered: root.placed = true }
    radius: Theme.radius * Style.button.radius
    color: Style.button.on.fill; border.width: 0
    scale: item ? item.scale : 1          // it is pressed along with its button
    visible: item !== null && width > 0
    // item.x/y/width are read so that it follows the item when its row lays it out again
    // (asked of its parent: the item itself is shrunk while it is pressed, and the plate would stay beside its place)
    readonly property point at: item && item.parent && host ? (item.width, item.parent.x, item.parent.y, item.parent.mapToItem(host, item.x, item.y)) : Qt.point(0, 0)
    readonly property rect goal: Qt.rect(at.x, at.y, item ? item.width : 0, item ? item.height : 0)
    property real begin: 0
    property real end: 0
    x: (drop ? begin : slid) + pull; y: at.y
    width: drop ? end - begin : goal.width
    height: goal.height
    Behavior on slid { enabled: root.glides && !root.drop; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on y { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on width { enabled: root.glides && !root.drop; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on height { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }

    function flow() {
        if (!drop) return
        const on = goal.x > begin
        for (const [run, to, first] of [[back, goal.x, !on], [front, goal.x + goal.width, on]]) {
            run.stop()
            run.to = to
            run.duration = glides ? Anim.change * (first ? 0.8 : 1.35) : 0
            run.start()
        }
    }
    onGoalChanged: flow()
    onDropChanged: flow()
    NumberAnimation { id: back; target: root; property: "begin"; easing.type: Easing.OutCubic }
    NumberAnimation { id: front; target: root; property: "end"; easing.type: Easing.OutCubic }
}
