import QtQuick
import Kvarts 1.0

// A drag of files that leaves the window and goes on in the system (to another app), with the same card
// that followed the pointer inside the window as its picture.
//   ExternalDrag { id: ext }
//   ext.start(paths, items, copy)      // items: [{ name, icon, thumb }] as the file manager's drag has them
// The carrier must be started from a pointer press that is still held.
Item {
    id: ext
    property var paths: []
    property var items: []
    property bool copy: false
    property string plain: ""            // the text of the drag; empty = the paths
    property bool busy: false            // from start() until it is dropped or given up
    signal finished(bool taken)          // taken = somebody accepted it

    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.CopyAction | Qt.MoveAction | Qt.LinkAction
    Drag.hotSpot: Qt.point(-12, -12)
    Drag.mimeData: paths.length ? {
        "text/uri-list": paths.map(p => FilePick.url(p)).join("\r\n") + "\r\n",
        "text/plain": plain || paths.join("\n")
    } : /^(https?|ftp):\/\/\S+$/.test(plain) ? { "text/uri-list": plain + "\r\n", "text/plain": plain } : { "text/plain": plain }
    Drag.onDragFinished: action => { Drag.active = false; busy = false; finished(action !== Qt.IgnoreAction) }

    // drawn off to the side: the grab needs a visible item, but nobody should see this one
    DragCard {
        id: card
        x: -10000                        // a neighbour in a grid is only a few hundred away
        items: ext.items
        count: Math.max(1, ext.paths.length)
        copy: ext.copy
    }

    // `text`: something without a file is dragged (then `list` is empty)
    function start(list, thumbs, copyMode, text) {
        paths = (list || []).slice()
        items = (thumbs || []).slice()
        copy = copyMode === true
        plain = text || ""
        if (paths.length === 0 && !plain) return
        busy = true
        // a drag must not hang on the picture: without it the drag still starts, just bare
        const go = () => { if (!Drag.active) Drag.active = true }
        const t = Qt.createQmlObject('import QtQuick; Timer { interval: 150; running: true; repeat: false }', ext)
        t.triggered.connect(go)
        card.grabToImage(r => {
            Drag.imageSource = r.url
            t.stop(); t.destroy()
            go()
        })
    }
}
