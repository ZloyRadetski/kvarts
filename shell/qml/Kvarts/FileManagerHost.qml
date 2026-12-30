pragma Singleton
import Quickshell
import QtQuick

// The file-manager window's side of files.sock, for the trusted `file-manager` slot only.
// kvarts-filed refuses ManagerHost and all mutating commands from any other UI slot.
Singleton {
    id: root
    property bool serving: false
    property var places: []
    property var windows: []          // [{ id, startDir, selectPath }]
    property string clipOp: ""        // "copy" | "cut" | ""
    property var clipPaths: []
    property var activeJobs: ({})     // job_id -> JobProgress
    property var jobSpeeds: ({})      // job_id -> [speed_bps, ...] (last 60 samples)
    property var contextApps: []      // [{ id, name, icon, kind }]
    property var formats: ({ enter: [], inside: [], pack: [], convert: [] })   // what can be done with which files
    property var locked: null         // { path, wrong }: this archive needs a password
    property var conflict: null       // { job_id, src, dst, src_is_dir, dst_is_dir, src_size, src_mtime, dst_size, dst_mtime }
    property bool canUndo: false
    property string undoLabel: ""
    property real undoAt: 0          // when that changed last: whether it is about what was done just now
    property bool canRedo: false
    property string redoLabel: ""

    // In-app drag-and-drop state shared across tabs, panes, and sidebar (window-space coordinates)
    property bool dragActive: false
    property var dragOwner: null      // the folder it began in: dragWinX/Y are places of the window that shows it
    property var dragSources: []
    property var dragItems: []        // up to 3 preview entries: [{ name, icon, thumb, is_dir }]
    property bool dragCopy: false
    property string dragSourceDir: ""
    property real dragWinX: -1
    property real dragWinY: -1
    property var dragTarget: null     // { kind: "dir"|"trash", path: string, label: string }
    signal dragDropped(real winX, real winY, var sources, bool copyMode)

    signal dirListing(var msg)
    signal dirChanged(string dir)
    signal mkdirResult(var msg)
    signal metaReady(var msg)
    signal thumbReady(int seq, string path, string thumb)
    signal peekReady(int seq, var items)     // [{ path, width, height, duration_ms, count, pics, lines }], empty ones left out
    signal statResult(var msg)
    signal opResult(var msg)
    signal diskFreeResult(var msg)
    signal propsReady(var msg)
    signal openWithApps(var msg)
    signal subdirsReady(var msg)
    signal fileHashReady(var msg)
    signal jobFinished(var msg)
    signal batchNames(var msg)               // what batchRename(…, dry) would do: { seq, names, error }
    property var jobThings: ({})             // job_id -> how many files and folders it was given

    property int _seq: 0
    property int _winSeq: 0
    property int _jobSeq: 0
    function nextSeq() { _seq += 1; return _seq }

    function serve() {
        if (serving) return
        serving = true
        sock.wanted = true
        if (sock.connected) {
            sock.send({ cmd: "manager_host" })
            sock.send({ cmd: "places" })
            loadContextApps()
        }
    }

    // `resume`: no folder was named, the tabs of the last window may come back
    function openWindow(startDir, selectPath, resume) {
        _winSeq += 1
        const list = windows.slice()
        list.push({
            id: _winSeq,
            resume: resume === true && windows.length === 0,
            startDir: startDir || Quickshell.env("HOME") || "/",
            selectPath: selectPath || ""
        })
        windows = list
    }

    function closeWindow(winId) {
        windows = windows.filter(w => w.id !== winId)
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
            sort_desc: opts.sortDesc === true,
            dirs_first: opts.dirsFirst !== false,
            watch: false,
            pane: opts.pane || opts.watchKey || "",
            recursive: opts.recursive === true,
            narrow: opts.narrow || {},
            archives: true
        })
        return seq
    }

    function watch(key, dir) { sock.send({ cmd: "watch", key: key, dir: dir || "" }) }
    function unwatch(key) { sock.send({ cmd: "watch", key: key, dir: "" }) }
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

    function diskFree(path) {
        const seq = nextSeq()
        sock.send({ cmd: "disk_free", seq: seq, path: path })
        return seq
    }

    // `recent`: it may be written down among the files opened lately
    function openFile(path, recent) {
        const seq = nextSeq()
        sock.send({ cmd: "open_file", seq: seq, path: path, recent: recent === true })
        return seq
    }

    function clearRecent() {
        const seq = nextSeq()
        sock.send({ cmd: "clear_recent", seq: seq })
        return seq
    }

    // tag: "red" | "orange" | "yellow" | "green" | "blue" | "purple" | "grey"
    function setTag(paths, tag, on) {
        const seq = nextSeq()
        sock.send({ cmd: "set_tag", seq: seq, paths: paths || [], tag: tag, on: on === true })
        return seq
    }

    function openTerminal(dir) {
        sock.send({ cmd: "open_terminal", dir: dir || "" })
    }

    function rename(path, newName) {
        const seq = nextSeq()
        sock.send({ cmd: "rename", seq: seq, path: path, new_name: newName })
        return seq
    }

    function trash(paths) {
        const seq = nextSeq()
        sock.send({ cmd: "trash", seq: seq, paths: paths || [] })
        return seq
    }

    function restoreTrash(paths) {
        const seq = nextSeq()
        sock.send({ cmd: "restore_trash", seq: seq, names: paths || [] })
        return seq
    }

    function emptyTrash() {
        const seq = nextSeq()
        sock.send({ cmd: "empty_trash", seq: seq })
        return seq
    }

    function deletePermanent(paths) {
        const seq = nextSeq()
        sock.send({ cmd: "delete", seq: seq, paths: paths || [] })
        return seq
    }

    function clipboardSet(op, paths) {
        sock.send({ cmd: "clipboard_set", op: op, paths: paths || [] })
    }

    function pasteInto(destDir) {
        if (!destDir || !clipPaths || clipPaths.length === 0) return
        if (clipOp !== "copy" && clipOp !== "cut") return
        _jobSeq += 1
        const jobId = "j" + _jobSeq + "_" + Date.now()
        jobThings[jobId] = clipPaths.length
        sock.send({
            cmd: "copy_move",
            job_id: jobId,
            op: clipOp === "cut" ? "move" : "copy",
            sources: clipPaths.slice(),
            dest_dir: destDir
        })
    }

    function cancelJob(jobId) {
        sock.send({ cmd: "job_cancel", job_id: jobId })
    }

    function pauseJob(jobId) {
        sock.send({ cmd: "job_pause", job_id: jobId })
    }

    function resumeJob(jobId) {
        sock.send({ cmd: "job_resume", job_id: jobId })
    }

    function loadContextApps() {
        const seq = nextSeq()
        sock.send({ cmd: "context_apps", seq: seq })
        return seq
    }

    function openInApp(appId, path) {
        const seq = nextSeq()
        sock.send({ cmd: "open_in_app", seq: seq, app_id: appId, path: path })
        return seq
    }

    function duplicate(paths) {
        const seq = nextSeq()
        sock.send({ cmd: "duplicate", seq: seq, paths: paths || [] })
        return seq
    }

    function makeLink(target, destDir) {
        const seq = nextSeq()
        sock.send({ cmd: "make_link", seq: seq, target: target, dest_dir: destDir || "" })
        return seq
    }

    function extractJob(path, destDir, intoSubdir) {
        _jobSeq += 1
        const jobId = "j" + _jobSeq + "_" + Date.now()
        sock.send({
            cmd: "extract_job",
            job_id: jobId,
            path: path,
            dest_dir: destDir,
            into_subdir: intoSubdir !== false
        })
        return jobId
    }

    function compressJob(paths, destPath, format) {
        _jobSeq += 1
        const jobId = "j" + _jobSeq + "_" + Date.now()
        sock.send({
            cmd: "compress_job",
            job_id: jobId,
            paths: paths || [],
            dest_path: destPath,
            format: format || "zip"
        })
        return jobId
    }

    function listSubdirs(dir) {
        const seq = nextSeq()
        sock.send({ cmd: "list_subdirs", seq: seq, dir: dir || "/" })
        return seq
    }

    function fileHash(path) {
        const seq = nextSeq()
        sock.send({ cmd: "file_hash", seq: seq, path: path })
        return seq
    }

    function resolveConflict(jobId, action, applyAll, newName) {
        conflict = null
        sock.send({
            cmd: "job_resolve",
            job_id: jobId,
            action: action,
            apply_all: applyAll === true,
            new_name: newName || ""
        })
    }

    function props(path) {
        const seq = nextSeq()
        sock.send({ cmd: "props", seq: seq, path: path })
        return seq
    }

    function propsStop(seq) { sock.send({ cmd: "props_stop", seq: seq }) }

    function chmod(path, mode) {
        const seq = nextSeq()
        sock.send({ cmd: "chmod", seq: seq, path: path, mode: mode })
        return seq
    }

    function openWithList(path) {
        const seq = nextSeq()
        sock.send({ cmd: "open_with_list", seq: seq, path: path })
        return seq
    }

    function openWith(path, desktopId, setDefault) {
        const seq = nextSeq()
        sock.send({ cmd: "open_with", seq: seq, path: path, desktop_id: desktopId, set_default: setDefault === true })
        return seq
    }

    function undo() {
        const seq = nextSeq()
        sock.send({ cmd: "undo", seq: seq })
        return seq
    }

    function redo() {
        const seq = nextSeq()
        sock.send({ cmd: "redo", seq: seq })
        return seq
    }

    function mountDevice(device) {
        const seq = nextSeq()
        sock.send({ cmd: "mount", seq: seq, device: device })
        return seq
    }

    function unmountDevice(device, eject) {
        const seq = nextSeq()
        sock.send({ cmd: "unmount", seq: seq, device: device, eject: eject === true })
        return seq
    }

    function touch(dir, name) {
        const seq = nextSeq()
        sock.send({ cmd: "touch", seq: seq, dir: dir, name: name })
        return seq
    }

    // Files of another kind out of `paths` (`to`: one of formats.convert), in `destDir`
    function convertJob(paths, to, destDir) {
        _jobSeq += 1
        const jobId = "j" + _jobSeq + "_" + Date.now()
        sock.send({ cmd: "convert_job", job_id: jobId, paths: paths || [], to: to, dest_dir: destDir })
        return jobId
    }

    // The answer to `locked`; an empty one gives up
    function archivePassword(password) {
        if (!locked) return
        const path = locked.path
        locked = null
        sock.send({ cmd: "archive_password", path: path, password: password || "" })
    }

    // `template` may have {name}, {date} and {n} (counted from `start`, at least `digits` long). `dry`: only the names,
    // answered with batchNames
    function batchRename(paths, find, replace, template, start, digits, dry) {
        const seq = nextSeq()
        sock.send({
            cmd: "batch_rename",
            seq: seq,
            paths: paths || [],
            find: find || "",
            replace: replace || "",
            template: template || "",
            start: start === undefined ? 1 : start,
            digits: digits || 0,
            dry: dry === true
        })
        return seq
    }

    function transfer(op, sources, destDir) {
        if (!destDir || !sources || sources.length === 0) return
        _jobSeq += 1
        const jobId = "j" + _jobSeq + "_" + Date.now()
        jobThings[jobId] = sources.length
        sock.send({
            cmd: "copy_move",
            job_id: jobId,
            op: op === "copy" ? "copy" : "move",
            sources: sources.slice(),
            dest_dir: destDir
        })
    }

    function copyText(text) {
        if (!text) return
        sock.send({ cmd: "copy_text", text: text })
    }

    function beginDrag(sources, items, sourceDir, copyMode, winX, winY, owner) {
        dragOwner = owner || null
        dragSources = (sources || []).slice()
        dragItems = (items || []).slice(0, 3)
        dragSourceDir = sourceDir || ""
        dragCopy = copyMode === true
        dragWinX = winX !== undefined ? winX : -1
        dragWinY = winY !== undefined ? winY : -1
        dragTarget = null
        dragActive = dragSources.length > 0
    }

    function updateDrag(winX, winY, copyMode) {
        if (!dragActive) return
        dragWinX = winX
        dragWinY = winY
        dragCopy = copyMode === true
    }

    function setDragTarget(target) {
        dragTarget = target || null
    }

    function finishDrag(winX, winY, copyMode) {
        if (!dragActive) return
        const srcs = dragSources.slice()
        const target = dragTarget
        const cp = copyMode === true
        endDrag()
        if (target && target.path) {
            if (target.kind === "trash") {
                trash(srcs)
            } else if (target.kind === "tag") {
                setTag(srcs, target.path.slice(4), true)
            } else if (target.kind === "shelf") {
                Shelf.add(srcs, false)
            } else if (srcs.indexOf(target.path) < 0) {
                transfer(cp ? "copy" : "move", srcs, target.path)
            }
        } else {
            dragDropped(winX, winY, srcs, cp)
        }
    }

    function endDrag() {
        dragActive = false
        dragOwner = null
        dragSources = []
        dragItems = []
        dragSourceDir = ""
        dragCopy = false
        dragWinX = -1
        dragWinY = -1
        dragTarget = null
    }

    function _handleOpen(paths, select) {
        if (!paths || paths.length === 0) {
            openWindow(Quickshell.env("HOME") || "/", "", true)
            return
        }
        for (let i = 0; i < paths.length; i++) {
            const p = String(paths[i] || "").trim()
            if (p === "") continue
            if (select) {
                const idx = p.lastIndexOf("/")
                const parent = idx <= 0 ? "/" : p.slice(0, idx)
                openWindow(parent, p)
            } else {
                openWindow(p, "")
            }
        }
    }

    KvartsSocket {
        id: sock
        name: "files"
        wanted: root.serving
        onConnectedChanged: {
            if (connected && root.serving) {
                sock.send({ cmd: "manager_host" })
                sock.send({ cmd: "places" })
                root.loadContextApps()
            }
        }
        onMessage: e => {
            if (!root.serving) return
            switch (e.type) {
            case "manager_open":
                root._handleOpen(e.paths || [], e.select === true)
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
            case "op_result":
                root.opResult(e)
                break
            case "disk_free_result":
                root.diskFreeResult(e)
                break
            case "clipboard_state":
                root.clipOp = e.op || ""
                root.clipPaths = e.paths || []
                break
            case "job_progress": {
                const next = Object.assign({}, root.activeJobs)
                const speeds = Object.assign({}, root.jobSpeeds)
                if (e.state === "running" || e.state === "paused" || e.state === "scanning") {
                    next[e.job_id] = e
                    const arr = (speeds[e.job_id] || []).slice()
                    arr.push(e.state === "paused" ? 0 : (e.speed_bps || 0))
                    if (arr.length > 60) arr.shift()
                    speeds[e.job_id] = arr
                } else {
                    delete next[e.job_id]
                    delete speeds[e.job_id]
                    root.jobFinished(e)
                    delete root.jobThings[e.job_id]
                }
                root.jobSpeeds = speeds
                root.activeJobs = next
                break
            }
            case "batch_names":
                root.batchNames(e)
                break
            case "formats":
                root.formats = e
                break
            case "archive_locked":
                root.locked = e
                break
            case "job_conflict":
                root.conflict = e
                break
            case "props_result":
                root.propsReady(e)
                break
            case "open_with_apps":
                root.openWithApps(e)
                break
            case "context_apps_result":
                root.contextApps = e.apps || []
                break
            case "subdirs_result":
                root.subdirsReady(e)
                break
            case "file_hash_result":
                root.fileHashReady(e)
                break
            case "undo_state":
                root.undoAt = Date.now()
                root.canUndo = e.can_undo === true
                root.undoLabel = e.undo_label || ""
                root.canRedo = e.can_redo === true
                root.redoLabel = e.redo_label || ""
                break
            }
        }
    }
}
