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
    // the first place is taken at once: the row is laid out in several steps
    property bool placed: false
    readonly property bool glides: placed && !snap
    Timer { interval: 80; running: root.visible && !root.placed; onTriggered: root.placed = true }
    radius: Theme.rCtl
    color: Theme.accent; border.width: 0
    scale: item ? item.scale : 1          // it is pressed along with its button
    visible: item !== null && width > 0
    // item.x/y/width are read so that it follows the item when its row lays it out again
    readonly property point at: item && host ? (item.x, item.y, item.width, item.mapToItem(host, 0, 0)) : Qt.point(0, 0)
    x: at.x; y: at.y
    width: item ? item.width : 0
    height: item ? item.height : 0
    Behavior on x { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on y { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on width { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
    Behavior on height { enabled: root.glides; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
}
