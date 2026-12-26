pragma Singleton
import Quickshell
import QtQuick

// The Kvarts file chooser, served by kvarts-filed (`files.sock`). Most code wants FileButton
// (Kvarts.Controls); this is for custom controls:
//   const tag = FilePick.open({ what: "image", title: "", start: "", multiple: false, filters: [] },
//                             { accepted: (path, paths) => ..., canceled: () => ... })
//   const tag = FilePick.save({ title: "", start: "", currentName: "shot.png", filters: [] },
//                             { accepted: path => ..., canceled: () => ... })
//   FilePick.cancel(tag)
Singleton {
    id: root

    function open(opts, handlers) {
        const o = opts || ({})
        const preset = o.preset || o.what || "file"
        const mode = o.mode || (preset === "folder" ? "folder" : "open")
        return pickCalls.ask({
            cmd: "pick_file",
            mode: mode,
            preset: preset,
            multiple: o.multiple === true,
            title: o.title || "",
            accept_label: o.acceptLabel || "",
            start: o.start || "",
            current_name: o.currentName || "",
            filters: o.filters || [],
            current_filter: o.currentFilter || ""
        }, handlers)
    }

    function save(opts, handlers) {
        const o = Object.assign({}, opts || ({}), { mode: "save" })
        return open(o, handlers)
    }

    function cancel(tag) { pickCalls.cancel(tag) }

    // a path as the address Image and the like take: "%", "#" and "?" in names stay part of the name
    function url(path) { return path ? "file://" + String(path).split("/").map(encodeURIComponent).join("/") : "" }

    PickCalls {
        id: pickCalls
        socketName: "files"
        cancelCmd: "pick_file_cancel"
        onMessage: e => {
            if (e.type !== "file_picked") return
            const h = pickCalls.take(e.tag)
            if (!h) return
            if (e.state === "accept") {
                const paths = Array.isArray(e.paths) && e.paths.length > 0 ? e.paths : (e.path ? [e.path] : [])
                if (h.accepted) h.accepted(e.path || paths[0] || "", paths)
            } else if (h.canceled) {
                h.canceled()
            }
        }
    }
}
