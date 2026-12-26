import QtQuick
import Kvarts 1.0

// The mouse of something that stands for files: a click is a click, pulling it takes the files out to any program.
//   FileArea {
//       paths: note.files; picture: note.image
//       onClicked: m => …
//       onTaken: …                       // somebody accepted the files
//   }
// `text` instead of `paths` drags a text. `swipe` ("left" | "right"): pulling to that side moves the card itself
// (`pull` px, bind it to the card) and lets it go with `swiped`; it also works with nothing to drag.
MouseArea {
    id: area
    property var paths: []
    property string text: ""
    property string picture: ""             // drawn under the pointer: a path,
    property string icon: ""                // or an icon name
    property string name: ""
    property string swipe: ""
    property real pull: 0
    readonly property bool dragging: ext.busy
    signal swiped()
    signal taken()

    property point from: Qt.point(0, 0)
    property string way: ""                 // "" undecided | "swipe" | "out" | "still"
    property bool moved: false

    preventStealing: true
    onPressed: m => { from = mapToItem(null, m.x, m.y); way = ""; moved = false }
    onPositionChanged: m => {
        if (!pressed || !(pressedButtons & Qt.LeftButton)) return
        const at = mapToItem(null, m.x, m.y)
        const dx = at.x - from.x, dy = at.y - from.y
        if (way === "" && Math.hypot(dx, dy) > Qt.styleHints.startDragDistance) {
            const aside = swipe === "right" ? dx : swipe === "left" ? -dx : 0
            way = aside > Math.abs(dy) ? "swipe" : (paths.length || text) ? "out" : "still"
            moved = true
            if (way === "out") {
                const shown = (paths.length ? paths : [text]).slice(0, 3)
                ext.start(paths, shown.map((p, i) => ({
                    name: i === 0 && name ? name : String(p).split("/").pop(),
                    icon: icon || "text-x-generic", thumb: i === 0 ? picture : ""
                })), true, text)
            }
        }
        if (way === "swipe") { back.stop(); pull = swipe === "right" ? Math.max(0, dx) : Math.min(0, dx) }
    }
    onReleased: settle()
    onCanceled: settle()
    function settle() {
        if (way !== "swipe") return
        if (Math.abs(pull) > Math.min(120, width / 4)) swiped()
        else back.restart()
    }
    NumberAnimation { id: back; target: area; property: "pull"; to: 0; duration: Anim.ms(180); easing.type: Easing.OutCubic }
    ExternalDrag { id: ext; onFinished: ok => { if (ok) area.taken() } }
}
