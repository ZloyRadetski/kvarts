pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Notifications as published by kvarts-notifyd (notify.sock).
Singleton {
    id: root
    property var list: []               // on screen now
    property var history: []            // kept ones, newest first
    property var clocks: ({})           // id -> { total, left, held, at }: the time of those on screen; `NoteTime` draws it
    property bool dnd: false            // do not disturb
    readonly property int unseen: history.filter(n => !n.seen).length

    function send(cmd) { sock.send(cmd) }
    function dismiss(id) { send({ cmd: "dismiss", id }) }
    function invoke(id, action) { send({ cmd: "invoke", id, action }) }

    // what was removed last, for a view made just after to offer it back: when (ms) and whether it was everything
    property double removedAt: 0
    property bool removedAll: false
    function forget(id) { removedAt = Date.now(); removedAll = false; send({ cmd: "forget", id }) }
    function clearHistory() { removedAt = Date.now(); removedAll = true; send({ cmd: "clear_history" }) }
    // brings it back, for up to 30 seconds
    function undo() { removedAt = 0; send({ cmd: "undo" }) }
    function markSeen() { send({ cmd: "seen" }) }
    function setDnd(on) { send({ cmd: "set_dnd", on }) }

    // the pointer is over its popup: it stays until this is taken back
    function hold(id, on) { send({ cmd: "hold", id, on }) }
    // something done with the files it is about: "reveal" (file manager, selected), "open", "copy", "shelf";
    // for our own shots and recordings also "edit", "save" (a copied shot becomes a file), "trash"
    function files(id, what) { send({ cmd: "files", id, what }) }
    // what is worth offering for it: [{ what, icon, label }]
    function acts(n) {
        if (!n || !(n.files || []).length) return []
        const all = {
            edit: { icon: "edit-rename-symbolic", label: I18n.tr("Edit") },
            save: { icon: "document-save-symbolic", label: I18n.tr("Save to a file") },
            open: { icon: n.kind === "recording" ? "media-playback-start-symbolic" : "window-new-symbolic", label: I18n.tr("Open") },
            shelf: { icon: "kvarts-shelf-symbolic", label: I18n.tr("Put on the shelf") },
            copy: { icon: "edit-copy-symbolic", label: I18n.tr("Copy") },
            trash: { icon: "user-trash-symbolic", label: I18n.tr("Move to Trash") }
        }
        const which = n.kind === "screenshot" ? ["edit", "shelf", "copy", "trash"]
                    : n.kind === "screenshot-copy" ? ["edit", "save", "shelf"]
                    : n.kind === "recording" ? ["open", "shelf", "copy", "trash"] : ["open", "shelf", "copy"]
        return which.map(w => Object.assign({ what: w }, all[w]))
    }
    // how its picture is best drawn: "banner" (wide, above the text), "side" (tall), "avatar" (small or square),
    // "" = it has only an icon
    function shape(n) {
        const w = n ? (n.image_w || 0) : 0, h = n ? (n.image_h || 0) : 0
        if (!w || !h) return ""
        if (w / h > 1.25 && w >= 200) return "banner"
        if (w / h < 0.8 && h >= 200) return "side"
        return w >= 200 && (n.files || []).length ? "banner" : "avatar"
    }

    // a click on a notification: its program comes to the front, on the thing it was about if it takes that.
    // one about a file leads to that file. `live` = its popup is still up; a click closes it unless the program takes the click itself.
    // Raising or starting windows needs the "windows.read" and "windows.control" permissions.
    function open(n, live) {
        // a kept one has it only while its program still listens
        const invoked = n.has_default === true
        if (!invoked && (n.files || []).length) {
            files(n.id, n.kind === "screenshot-copy" ? "edit" : "reveal")
            return
        }
        if (invoked) invoke(n.id, "default")
        else if (live) dismiss(n.id)
        const icon = String(n.icon || "")
        Windows.show([n.desktop, n.app, icon.indexOf("/") < 0 ? icon : ""], invoked)
    }
    function keep(e) { history = (e.history || []).slice().reverse(); dnd = e.dnd === true }
    function timed(l, id, total, left, held) {
        const c = {}
        for (const n of l) if (clocks[n.id]) c[n.id] = clocks[n.id]
        if (total > 0) c[id] = { total, left, held, at: Date.now() }; else delete c[id]
        clocks = c
    }
    function handle(e) {
        if (e.type === "snapshot") {
            list = e.notifications
            for (const n of list) timed(list, n.id, n.timeout_ms, n.left_ms, n.held)
            keep(e)
        }
        else if (e.type === "time") { if (clocks[e.id]) timed(list, e.id, clocks[e.id].total, e.left_ms, e.held) }
        else if (e.type === "history") keep(e)
        else if (e.type === "notify") {
            const i = list.findIndex(n => n.id === e.notification.id)
            const l = list.slice()
            if (i >= 0) l[i] = e.notification; else l.push(e.notification)
            timed(l, e.notification.id, e.notification.timeout_ms, e.notification.left_ms, e.notification.held)
            list = l
        } else if (e.type === "close") list = list.filter(n => n.id !== e.id)
    }

    KvartsSocket {
        id: sock
        name: "notify"
        onMessage: msg => root.handle(msg)
    }
}
