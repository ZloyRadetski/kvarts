pragma Singleton
import Quickshell
import QtQuick

// The file-picker window's side of files.sock, for the trusted `file-picker` slot only.
// kvarts-filed refuses FileHost and all browsing commands from any other UI slot.
Singleton {
    id: root
    property bool serving: false
    property var request: null
    property var places: []

    signal dirListing(var msg)
    signal dirChanged(string dir)
    signal mkdirResult(var msg)
    signal metaReady(var msg)
    signal thumbReady(int seq, string path, string thumb)
    signal peekReady(int seq, var items)     // [{ path, width, height, duration_ms, count, pics, lines }], empty ones left out
    signal statResult(var msg)

    property int _seq: 0
    function nextSeq() { _seq += 1; return _seq }

    function serve() {
        if (serving) return
        serving = true
        sock.wanted = true
        if (sock.connected) sock.send({ cmd: "file_host" })
    }

    function browse(opts) {
        const seq = nextSeq()
        sock.send({
            cmd: "browse",
            seq: seq,
            dir: opts.dir || "",
            query: opts.query || "",
            filter: opts.filter || null,
            only_dirs: opts.onlyDirs === true,
            show_hidden: opts.showHidden === true,
            sort: opts.sort || "name",
            pane: opts.pane || "",
            sort_desc: opts.sortDesc === true,
            dirs_first: opts.dirsFirst !== false,
            watch: opts.watch === true,
            recursive: opts.recursive === true,
            narrow: opts.narrow || {}
        })
        return seq
    }

    function loadPlaces() { sock.send({ cmd: "places" }) }
    function setBookmark(path, add) { sock.send({ cmd: "bookmark", path: path, add: add === true }) }
    function reorderPlaces(paths) { sock.send({ cmd: "places_order", paths: paths || [] }) }

    function mkdir(dir, name) {
        const seq = nextSeq()
        sock.send({ cmd: "mkdir", seq: seq, dir: dir, name: name })
        return seq
    }

    function inspect(path) {
        const seq = nextSeq()
        sock.send({ cmd: "inspect", seq: seq, path: path })
        return seq
    }

    function requestThumbs(paths, size, video, pane) {
        const seq = nextSeq()
        sock.send({ cmd: "thumbs", seq: seq, paths: paths, size: size || "normal", video: video === true, pane: pane || "" })
        return seq
    }

    // what a view draws of its files besides the name: proportions, what is in a folder, how a text begins.
    // Answered in parts; a newer request of the same `pane` stops the older one
    function requestPeek(paths, video, pane) {
        const seq = nextSeq()
        sock.send({ cmd: "peek", seq: seq, paths: paths, video: video === true, pane: pane || "" })
        return seq
    }

    function stat(path) {
        const seq = nextSeq()
        sock.send({ cmd: "stat", seq: seq, path: path })
        return seq
    }

    function answer(id, paths, state, currentFilter, choices) {
        sock.send({
            cmd: "file_answer",
            id: id,
            paths: paths || [],
            state: state,
            current_filter: currentFilter || "",
            choices: choices || ({})
        })
    }

    KvartsSocket {
        id: sock
        name: "files"
        wanted: root.serving
        onConnectedChanged: {
            if (connected && root.serving) {
                sock.send({ cmd: "file_host" })
            } else if (!connected) {
                root.request = null
            }
        }
        onMessage: e => {
            if (!root.serving) return
            switch (e.type) {
            case "file_request":
                root.request = e.request || null
                break
            case "dir_listing":
                root.dirListing(e)
                break
            case "dir_changed":
                root.dirChanged(e.dir || "")
                break
            case "places":
                root.places = e.items || []
                break
            case "mkdir_result":
                root.mkdirResult(e)
                break
            case "meta":
                root.metaReady(e)
                break
            case "thumb_ready":
                root.thumbReady(e.seq || 0, e.path || "", e.thumb || "")
                break
            case "peek":
                root.peekReady(e.seq || 0, e.items || [])
                break
            case "stat_result":
                root.statResult(e)
                break
            }
        }
    }
}
