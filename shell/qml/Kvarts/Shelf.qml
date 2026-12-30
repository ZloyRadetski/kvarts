pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The shelf: things put aside for a moment, kept by kvarts-filed (files.sock) also over a reboot. Files stay where
// they are, the shelf knows only their paths. Needs the package permission "shelf".
//     Shelf.items            [{id, kind, path, text, name, pinned, own, missing, is_dir, size, icon, thumb}], newest first;
//                            kind: "file" | "image" (its own copy, there is no other file) | "text" | "link"
//     Shelf.add(paths, show) paths or file:// addresses; `show` opens the shelf too
//     Shelf.addText(t, show) a text or a link
//     Shelf.takes(drag)      can this drag be put there?
//     Shelf.addDrop(drop, show)  whatever was dropped: files, a picture without a file, a link, a text; false = nothing of it
//     Shelf.remove(ids, stay)    from the shelf only; `stay`: a shelf left empty stays open, to take it back there
//     Shelf.undo()           bring back what the last remove took off, for up to 30 seconds
//     Shelf.pin(ids, on)     a pinned one stays when it is taken
//     Shelf.taken(ids)       they were dragged somewhere: they leave, unless pinned or Settings says otherwise
//     Shelf.act(ids, what)   "reveal", "open", "copy", "archive", "edit", "save"
//     Shelf.show(on)         true, false; without an argument the other way round
//     Shelf.view             {open, folded, near, keys (called by its shortcut), x, y, output}, Shelf.place(view) what the user has made of it (a shelf package)
//     Shelf.area             {output, x, y, w, h}: where a drop is taken now, null = nowhere (a shelf package sets it)
//     Shelf.under(win, x, y) is that place of our own window covered by it, or almost? A drag the window draws itself has to become
//                            one of the system there (ExternalDrag), or the shelf never hears of it
//     Shelf.refused(why)     something was not put there
Singleton {
    id: root
    property var items: []
    property var view: ({ open: false, folded: false, near: false, keys: false, x: 0, y: 0, output: "" })
    property var area: null
    // asked early: the list of windows comes a moment after the first question, too late for a drag under way
    readonly property bool placed: Windows.connected && area !== null
    readonly property bool open: view.open
    readonly property bool connected: sock.connected
    signal refused(string why)

    function send(cmd) { sock.send(cmd) }
    function add(paths, show) { if (paths.length) send({ cmd: "shelf_add", paths: paths, show: show === true }) }
    function addText(text, show) { if (String(text).trim()) send({ cmd: "shelf_add", text: String(text), show: show === true }) }
    function remove(ids, stay) { send({ cmd: "shelf_remove", ids, stay: stay === true }) }
    function undo() { send({ cmd: "shelf_undo" }) }
    function pin(ids, on) { send({ cmd: "shelf_pin", ids, pinned: on }) }
    function act(ids, what) { send({ cmd: "shelf_act", ids, what }) }
    function show(on) { send({ cmd: "shelf_show", open: on === undefined ? null : on }) }
    function place(v) {
        view = Object.assign({}, view, v, { near: false })
        send({ cmd: "shelf_place", view })
    }
    function under(win, x, y) {
        if (!placed) return false
        const s = Quickshell.screens.find(o => o.name === area.output), at = s ? Windows.placeOf(win) : null
        if (!at) return false
        const gx = at.x + x - s.x - area.x, gy = at.y + y - s.y - area.y
        // a little before its edge: KWin tells the shelf about a drag only when the pointer moves after it has begun
        const early = 48
        return gx >= -early && gy >= -early && gx <= area.w + early && gy <= area.h + early
    }
    function taken(ids) {
        if (Config.get("shelf.after", "remove") !== "remove") return
        const gone = items.filter(i => ids.includes(i.id) && !i.pinned).map(i => i.id)
        if (gone.length) remove(gone)
    }

    readonly property var pictures: ({ "image/png": "png", "image/jpeg": "jpg", "image/webp": "webp", "image/gif": "gif", "image/bmp": "bmp" })
    function takes(drag) { return drag.hasUrls || drag.hasText || (drag.formats || []).some(f => f in pictures) }
    function addDrop(drop, show) {
        const urls = drop.hasUrls ? Array.from(drop.urls).map(String) : []
        const files = urls.filter(u => u.startsWith("file://"))
        if (files.length) { add(files, show); return true }
        // a picture out of a web page: its address says little tomorrow, the picture itself is what was dragged
        for (const f in pictures) {
            if (!(drop.formats || []).includes(f)) continue
            const data = drop.getDataAsArrayBuffer(f)
            if (!data || !data.byteLength) continue
            const path = root.drops + nameOf(urls[0] || "", pictures[f])
            const file = writer.createObject(root, { path })
            file.setData(data)
            file.waitForJob()
            file.destroy()
            add([path], show)
            return true
        }
        const text = urls.length ? urls.join("\n") : drop.hasText ? drop.text : ""
        if (!text.trim()) return false
        addText(text, show)
        return true
    }
    readonly property string drops: (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/drops/"
    function nameOf(url, ext) {
        let name = url.split(/[?#]/)[0].split("/").pop()
        try { name = decodeURIComponent(name) } catch (e) { }
        name = name.replace(/\.[A-Za-z0-9]{2,5}$/, "").replace(/[\/\0-\x1f]/g, "").replace(/^\.+/, "").slice(0, 60)
        return (name || I18n.tr("Picture")) + "." + ext
    }
    Component { id: writer; FileView { preload: false; printErrors: true } }

    KvartsSocket {
        id: sock
        name: "files"
        onConnectedChanged: if (connected) send({ cmd: "shelf_watch" })
        onMessage: e => {
            if (e.type === "shelf") { root.items = e.items; root.view = e.view }
            else if (e.type === "shelf_refused") root.refused(e.error)
        }
    }
}
