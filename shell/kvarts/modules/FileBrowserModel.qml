import QtQuick
import Quickshell
import Kvarts 1.0

// Shared file-browser model used by both FileWindow (file-picker) and FileManagerWindow (file-manager).
// Talks to `host` (FilePickerHost or FileManagerHost) and exposes a single `picker` API to the
// replaceable browser package (`packages/file-pickers/<id>/Main.qml`).
QtObject {
    id: model

    required property var host
    property string watchKey: ""
    property bool isManager: false
    property string mode: "open"       // "open" | "save" | "folder" | "manage"
    property string preset: "file"
    property bool multiple: isManager
    property var filters: []
    property string currentFilter: ""
    property var activeFilterFn: null  // optional () => FileFilter

    property string dir: ""
    property var entries: []            // what is shown: `_all`, or one kind of it
    property var _all: []
    property string kindFilter: ""      // "" | "image" | "video" | "audio" | "archive" | "text" | "file"
    readonly property string homeDir: Quickshell.env("HOME") || ""
    property var facts: ({ dirs: 0, files: 0, bytes: 0, shares: [] })   // of the whole listing; shares: [{ kind, count, bytes }], the largest first
    property int total: 0
    property bool truncated: false
    property string error: ""
    property bool loading: false
    property bool protectedDir: false   // nothing can be put in it
    // a list and not a place on the disk: the files opened lately ("recent:"), those with a tag ("tag:red")
    readonly property bool isList: /^(recent:|tag:)/.test(dir)
    readonly property bool fixed: protectedDir && !isList    // what is in it cannot be changed either
    property string archive: ""         // the archive `dir` is in; nothing in it can be changed
    property string beside: ""          // the folder that archive lies in
    readonly property var formats: (host && host.formats) || { enter: [], inside: [], pack: [], convert: [] }
    readonly property bool enterArchives: Config.get("file_picker.enter_archives", true)
    // the search: a name, where to look, when it was changed, how large it is. It belongs to one step of the history:
    // a folder opened from what was found is shown whole, and going back finds it again
    property string scope: "below"      // "here" | "below" (the folders in it too) | "home" (the whole home folder)
    readonly property bool recursiveSearch: scope !== "here"
    property string since: ""           // "" | "day" | "week" | "month" | "year"
    property string big: ""             // "" | "small" (under 1 MB) | "medium" (100 MB) | "large" (1 GB) | "huge"
    readonly property bool searching: query !== "" || since !== "" || big !== ""
    property var _asks: ({})            // step of the history -> { query, scope, since, big }
    // set by the window that shows two folders side by side: less room, one list of places for both
    property bool paneSplit: false
    property bool sideHidden: false
    property var sideTarget: null       // the model a click on a place goes to; null = this one
    readonly property var places: host ? host.places : []
    property var meta: null
    property double diskFree: -1
    property double diskTotal: -1

    property string viewMode: "list"    // "grid" (tiles) | "list" | "columns"
    readonly property string viewSetting: Config.get("file_picker.view", "list")
    property string _viewDir: ""        // the folder `viewMode` was chosen for
    property string _viewHere: ""       // chosen by hand in a window that asks for pictures: it holds for the whole window
    property string thumbSize: Config.get("file_picker.thumb_size", "medium")
    property real zoom: 1.0
    property string renamingPath: ""
    property bool showPreview: (preset === "image" || preset === "video" || preset === "audio" || preset === "media" || preset === "archive")
                               ? true : Config.get("file_picker.preview_pane", true)
    property bool showHidden: Config.get("file_picker.show_hidden", false)
    property bool dirsFirst: Config.get("file_picker.dirs_first", true)
    property string sort: Config.get("file_picker.sort", "name")
    property bool sortDesc: false
    // the order that is seen: what was opened last is first there, until another order is asked for
    property bool _ownOrder: false
    readonly property string order: dir === "recent:" && !_ownOrder ? "recent" : sort
    readonly property bool videoThumbs: Config.get("file_picker.video_thumbs", true)
    property string query: ""

    property var selectedPaths: []
    property var _selSet: ({})
    property int selRev: 0
    property string focusedPath: ""
    property int anchorIndex: -1
    property string pendingSelectPath: ""
    property var _via: ({})   // folder -> the link it was entered through

    // Trash detection: true when browsing ~/.local/share/Trash/files
    readonly property string trashDir: {
        const ps = places || []
        for (let i = 0; i < ps.length; i++) {
            if (ps[i].group === "trash") return ps[i].path || ""
        }
        return ""
    }
    readonly property bool isTrash: trashDir !== "" && dir === trashDir

    // Clipboard state (from host in manager mode)
    readonly property string clipOp: (isManager && host && host.clipOp) ? host.clipOp : ""
    readonly property var clipPaths: (isManager && host && host.clipPaths) ? host.clipPaths : []
    readonly property bool hasClipboard: clipPaths.length > 0 && (clipOp === "copy" || clipOp === "cut")
    readonly property bool canUndo: (isManager && host && host.canUndo === true)
    readonly property string undoLabel: (isManager && host && host.undoLabel) ? host.undoLabel : ""
    readonly property bool canRedo: (isManager && host && host.canRedo === true)
    readonly property string redoLabel: (isManager && host && host.redoLabel) ? host.redoLabel : ""
    readonly property var contextApps: (isManager && host && host.contextApps) ? host.contextApps : []
    readonly property bool dragActive: (isManager && host && host.dragActive === true)
    readonly property var dragSources: (isManager && host && host.dragSources) ? host.dragSources : []
    readonly property var dragItems: (isManager && host && host.dragItems) ? host.dragItems : []
    readonly property bool dragCopy: (isManager && host && host.dragCopy === true)
    readonly property string dragSourceDir: (isManager && host && host.dragSourceDir) ? host.dragSourceDir : ""
    readonly property real dragWinX: (isManager && host && host.dragWinX !== undefined) ? host.dragWinX : -1
    readonly property real dragWinY: (isManager && host && host.dragWinY !== undefined) ? host.dragWinY : -1
    readonly property var dragTarget: (isManager && host) ? host.dragTarget : null

    property var _history: []
    property int _histPos: -1
    readonly property bool historyBack: _histPos > 0
    readonly property bool historyForward: _histPos >= 0 && _histPos < _history.length - 1

    property int _browseSeq: 0
    property string _shownKey: ""
    property bool _growing: false              // what is shown is the beginning of a search that still goes on
    property int _inspectSeq: 0
    property int _mkdirSeq: 0
    property int _renameSeq: 0
    property int _opSeq: 0
    property int _mountSeq: 0
    property int _diskSeq: 0
    property var _thumbs: ({})
    property var _thumbsInFlight: ({})
    property var _dirMap: ({})
    property var _entryMap: ({})

    signal thumbReady(string path, string thumb)
    signal splitRequested()
    signal besideListed(string dir, var entries)
    signal peeked()                                  // peekOf() knows more than before
    signal peekItems(var updated, bool hasDimensions)
    property var _peek: ({})                         // path -> { mtime, width, height, duration_ms, count, pics, lines }
    property var _peekInFlight: ({})
    property int peekRev: 0
    property int _peekSeq: 0
    signal mkdirDone(bool ok, string path, string error)
    // the same folder read again: a view keeps its place around these two
    signal aboutToRefresh()
    signal refreshed()
    signal renameDone(bool ok, string path, string error)
    signal opError(string message)
    signal opDone(string what, int count)      // "trash" | "rename" | "restore" | "delete": it has worked and can be told
    property var _doing: ({})                  // seq -> [what, count]
    signal namesReady(int seq, var names, string error)
    signal selectionChanged(string focusedPath)
    signal revealRequested(int index)   // an entry was selected by the model: scroll to it
    signal fileActivated(var entry)
    signal openInNewTabRequested(string path)
    signal confirmPermanentDelete(var paths)
    signal confirmEmptyTrash()
    signal propertiesRequested(string path)
    signal openWithRequested(string path)
    signal navigated(string path)
    signal subdirsLoaded(string dir, var subdirs)
    property int _subdirsSeq: 0

    function isSelected(path) { return _selSet[path] === true }
    function isDirPath(path) { return _dirMap[path] === true }
    function thumbOf(path) { return _thumbs[path] || "" }

    function isCut(path) {
        return clipOp === "cut" && clipPaths.indexOf(path) >= 0
    }

    function isBookmarked(path) {
        const ps = places || []
        for (let i = 0; i < ps.length; i++) {
            if (ps[i].group === "bookmark" && ps[i].path === path) return true
        }
        return false
    }

    function toggleBookmark(path) {
        const target = path || dir
        if (!target || !host) return
        host.setBookmark(target, !isBookmarked(target))
    }

    function reorderPlaces(paths) {
        if (!host || !host.reorderPlaces || !paths || paths.length === 0) return
        host.reorderPlaces(paths)
    }

    function zoomBy(delta) {
        zoom = Math.max(0.65, Math.min(2.5, Math.round((zoom + delta) * 20) / 20))
    }
    function zoomIn() { zoomBy(0.15) }
    function zoomOut() { zoomBy(-0.15) }
    function zoomReset() { zoom = 1.0 }

    function startInlineRename(path) {
        if (!isManager || protectedDir || isTrash) return
        const target = path || focusedPath
        if (!target) return
        renamingPath = target
    }
    // a listing that came while a name was being typed
    onRenamingPathChanged: if (renamingPath === "" && _held) Qt.callLater(_showHeld)
    property var _held: null
    function _showHeld() { const msg = _held; _held = null; if (msg) _listed(msg) }

    function commitInlineRename(newName) {
        const target = renamingPath
        renamingPath = ""
        const clean = String(newName || "").trim()
        if (!target || clean === "") return
        const e = entryByPath(target)
        if (e && e.name === clean) return
        renamePath(target, clean)
    }

    function cancelInlineRename() {
        renamingPath = ""
    }

    // The entry of `target` that leads to `from`, "" when `from` is not inside it
    function _childToward(target, from) {
        const base = target.replace(/\/+$/, "") + "/"
        const inside = [_via[from] || "", from].find(p => p.length > base.length && p.startsWith(base))
        return inside ? base + inside.slice(base.length).split("/")[0] : ""
    }

    function navigate(targetDir, pushHist) {
        const next = String(targetDir || "").trim()
        if (next === "") return
        // going back or up: the folder just left is selected. Not in a chooser, where the selection is the answer
        if (dir !== "") pendingSelectPath = isManager ? _childToward(next, dir) : ""
        if (_histPos >= 0 && pushHist !== false) _keepAsk(_histPos)
        const again = pushHist === false ? _asks[_histPos] : null
        query = again ? again.query : ""
        since = again ? again.since : ""
        big = again ? again.big : ""
        if (again) scope = again.scope
        _ownOrder = false
        selectedPaths = []
        _selSet = ({})
        selRev += 1
        focusedPath = ""
        anchorIndex = -1
        renamingPath = ""
        meta = null
        if (pushHist !== false) {
            const trimmed = _history.slice(0, _histPos + 1)
            if (trimmed.length === 0 || trimmed[trimmed.length - 1] !== next) {
                trimmed.push(next)
                _history = trimmed
                _histPos = trimmed.length - 1
                for (const k of Object.keys(_asks)) if (Number(k) >= _histPos) delete _asks[k]
            }
        } else if (_history.length === 0) {
            _history = [next]
            _histPos = 0
        }
        dir = next
        navigated(next)
        _doBrowse(true)
    }

    // a folder with one of its entries chosen
    function openAt(folder, path) {
        navigate(folder, true)
        pendingSelectPath = path
    }

    function _keepAsk(pos) {
        if (searching) _asks[pos] = { query: query, scope: scope, since: since, big: big }
        else delete _asks[pos]
    }

    function goBack() {
        if (!historyBack) return
        _keepAsk(_histPos)
        _histPos -= 1
        navigate(_history[_histPos], false)
    }

    function goForward() {
        if (!historyForward) return
        _keepAsk(_histPos)
        _histPos += 1
        navigate(_history[_histPos], false)
    }

    readonly property bool canGoUp: dir !== "" && dir !== "/" && !isList
    function goUp() {
        if (!canGoUp) return
        const idx = dir.lastIndexOf("/")
        const parent = idx <= 0 ? "/" : dir.slice(0, idx)
        navigate(parent, true)
    }

    function refresh() { _doBrowse(false) }

    function setQuery(q) {
        if (query === q) return
        query = q
        _doBrowse(false)
    }

    function setScope(to) {
        if (scope === to) return
        scope = to
        if (searching) _doBrowse(false)
    }
    // conditions besides the name; "" takes one away
    function setSince(to) { if (since !== to) { since = to; _doBrowse(false) } }
    function setBig(to) { if (big !== to) { big = to; _doBrowse(false) } }
    function endSearch() {
        if (!searching) return
        query = ""; since = ""; big = ""
        _doBrowse(false)
    }
    // a search at once: { dir, query, scope, since, big }, as the side panel keeps them
    function search(ask) {
        navigate(ask.dir, true)
        query = ask.query || ""; scope = ask.scope || "below"; since = ask.since || ""; big = ask.big || ""
        _doBrowse(false)
    }
    function _narrow() {
        const day = 86400, MB = 1048576
        const midnight = new Date(); midnight.setHours(0, 0, 0, 0)
        const back = ({ day: 0, week: 6 * day, month: 30 * day, year: 365 * day })[since]
        const span = ({ small: [0, MB - 1], medium: [MB, 100 * MB], large: [100 * MB, 1024 * MB], huge: [1024 * MB, 0] })[big] || [0, 0]
        return { since: back === undefined ? 0 : Math.floor(midnight.getTime() / 1000) - back, until: 0, least: span[0], most: span[1], everywhere: scope === "home" }
    }

    function setFilter(id) {
        if (currentFilter === id) return
        currentFilter = id
        _doBrowse(false)
    }

    function setSort(field, desc) {
        _ownOrder = true
        sort = field || "name"
        sortDesc = desc === true
        _doBrowse(false)
    }

    function setShowHidden(on) {
        showHidden = on === true
        _doBrowse(false)
    }

    function setViewMode(m) {
        viewMode = m === "grid" || m === "columns" ? m : "list"
        if (forPictures) _viewHere = viewMode
        else if (dir !== "") FileViews.remember(dir, viewMode)
    }
    readonly property bool forPictures: preset === "image" || preset === "video"
    // the look of a folder: what was chosen in it, else the setting, else by what is in it
    function _viewFor(path, f) {
        if (forPictures) return _viewHere || "grid"
        let known = FileViews.of(path) || viewSetting
        if (known === "columns" && isList) known = "list"      // nothing leads to such a list
        if (known !== "auto") return known
        const media = f.shares.reduce((n, s) => n + (s.kind === "image" || s.kind === "video" ? s.count : 0), 0)
        return f.dirs + f.files > 0 && media * 2 >= f.files ? "grid" : "list"
    }
    onViewSettingChanged: if (_viewDir !== "") viewMode = _viewFor(_viewDir, facts)

    function setKind(kind) {
        const next = kindFilter === kind ? "" : kind
        if (next === kindFilter) return
        kindFilter = next
        entries = _shownOf(_all)
        _dropUnseen()
    }
    // what the filter or the search took away is not chosen any more: "to trash" must not reach a file nobody sees
    function _dropUnseen() {
        if (selectedPaths.length === 0) return
        const left = {}
        for (const e of entries) left[e.path] = true
        const kept = selectedPaths.filter(p => left[p])
        if (kept.length !== selectedPaths.length) select(kept, kept[0] || "", -1)
    }
    function _shownOf(list) { return kindFilter === "" ? list : list.filter(e => !e.is_dir && _kindOf(e) === kindFilter) }
    function _kindOf(e) { return ["image", "video", "audio", "archive", "text"].indexOf(e.kind) >= 0 ? e.kind : "file" }
    function _factsOf(list) {
        const by = {}
        let dirs = 0, bytes = 0
        for (const e of list) {
            if (e.is_dir) { dirs += 1; continue }
            const k = _kindOf(e)
            const s = by[k] || (by[k] = { kind: k, count: 0, bytes: 0 })
            s.count += 1
            s.bytes += e.size
            bytes += e.size
        }
        return { dirs: dirs, files: list.length - dirs, bytes: bytes, shares: Object.values(by).sort((a, b) => b.bytes - a.bytes) }
    }

    function peekOf(path) { return _peek[path] || null }
    // keep cached peeks whose mtime still matches; views ask lazily for what is on screen
    function _resetPeek(list) {
        const next = {}
        const mtimes = {}
        for (const e of list) {
            mtimes[e.path] = e.mtime
            const old = _peek[e.path]
            if (old && old.mtime === e.mtime) next[e.path] = old
        }
        _peek = next
        _peekMtime = mtimes
        _peekInFlight = ({})
    }
    function requestPeek(paths) {
        if (!host || !host.requestPeek || !paths || paths.length === 0) return
        const missing = []
        let allInFlight = true
        for (let i = 0; i < paths.length; i++) {
            const p = paths[i]
            if (!_peek[p]) {
                missing.push(p)
                if (!_peekInFlight[p]) allInFlight = false
            }
        }
        if (missing.length === 0 || allInFlight) return
        const nextFlight = {}
        for (let i = 0; i < missing.length; i++) nextFlight[missing[i]] = true
        _peekInFlight = nextFlight
        _peekSeq = host.requestPeek(missing, videoThumbs, watchKey)
    }
    property var _peekMtime: ({})
    function setThumbSize(s) { thumbSize = (s === "small" || s === "large") ? s : "medium" }
    function setShowPreview(on) {
        showPreview = on === true
        if (showPreview && focusedPath !== "") _doInspect(focusedPath)
    }

    function createFolder(name) {
        if (!host) return
        _mkdirSeq = host.mkdir(dir, name)
    }

    function select(paths, focusP, anchor) {
        const list = Array.isArray(paths) ? paths : []
        const next = multiple ? list : (list.length > 0 ? [list[0]] : [])
        // Skip redundant updates (e.g. rubber-band move that didn't change the selection)
        let same = next.length === selectedPaths.length
        if (same) {
            for (let i = 0; i < next.length; i++) {
                if (next[i] !== selectedPaths[i]) { same = false; break }
            }
        }
        const f = focusP !== undefined ? focusP : (next.length > 0 ? next[next.length - 1] : "")
        if (same && f === focusedPath) return
        if (!same) {
            const set = {}
            for (let i = 0; i < next.length; i++) set[next[i]] = true
            _selSet = set
            selectedPaths = next
            selRev += 1
        }
        if (anchor !== undefined) anchorIndex = anchor
        focusItem(f)
        selectionChanged(f)
    }

    function invertSelection() {
        if (!multiple) return
        const next = entries.filter(e => (isManager || (mode === "folder" ? e.is_dir : !e.is_dir)) && !isSelected(e.path)).map(e => e.path)
        select(next, next[0] || "", 0)
    }

    function toggleSelect(path, index) {
        if (!multiple) {
            select([path], path, index)
            return
        }
        const cur = selectedPaths.slice()
        const pos = cur.indexOf(path)
        if (pos >= 0) cur.splice(pos, 1)
        else cur.push(path)
        select(cur, path, index)
    }

    function selectRange(toIndex) {
        if (!multiple || entries.length === 0) return
        const start = anchorIndex >= 0 ? anchorIndex : 0
        const lo = Math.max(0, Math.min(start, toIndex))
        const hi = Math.min(entries.length - 1, Math.max(start, toIndex))
        const picked = []
        for (let i = lo; i <= hi; i++) {
            const e = entries[i]
            if (isManager || (mode === "folder" ? e.is_dir : !e.is_dir)) picked.push(e.path)
        }
        select(picked, entries[toIndex].path, start)
    }

    function selectAll() {
        if (!multiple) return
        const picked = []
        for (let i = 0; i < entries.length; i++) {
            const e = entries[i]
            if (isManager || (mode === "folder" ? e.is_dir : !e.is_dir)) picked.push(e.path)
        }
        select(picked, picked.length > 0 ? picked[0] : "", 0)
    }

    function focusItem(path) {
        if (focusedPath === path) return
        focusedPath = path || ""
        if (focusedPath === "") {
            meta = null
            return
        }
        if (showPreview) _doInspect(focusedPath)
    }

    function activate(entry) {
        if (!entry) return
        if (entry.is_dir || (enterArchives && !isTrash && isArchive(entry))) {
            navigate(entry.path, true)
            return
        }
        if (isManager && host && host.openFile) {
            _opSeq = host.openFile(entry.path, Config.get("file_picker.recent", true))
            return
        }
        fileActivated(entry)
    }

    // ---- File manager operations (no-op unless isManager) ----

    function openEntry(entry) {
        if (!entry) return
        activate(entry)
    }

    function openInNewTab(path) {
        if (!isManager || !path) return
        openInNewTabRequested(path)
    }

    function renamePath(path, newName) {
        if (!isManager || !host || !host.rename) return
        _renameSeq = host.rename(path, newName)
        _doing[_renameSeq] = ["rename", 1]
    }

    function trashSelected(paths) {
        if (!isManager || !host || !host.trash) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        if (isTrash) {
            confirmPermanentDelete(list)
            return
        }
        _opSeq = host.trash(list)
        _doing[_opSeq] = ["trash", list.length]
    }

    function requestDeleteSelected(paths) {
        if (!isManager) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        confirmPermanentDelete(list)
    }

    function deletePermanent(paths) {
        if (!isManager || !host || !host.deletePermanent || !paths || paths.length === 0) return
        _opSeq = host.deletePermanent(paths)
        _doing[_opSeq] = ["delete", paths.length]
    }

    function restoreSelected(paths) {
        if (!isManager || !host || !host.restoreTrash || !isTrash) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        _opSeq = host.restoreTrash(list)
        _doing[_opSeq] = ["restore", list.length]
    }

    function requestEmptyTrash() {
        if (!isManager || !isTrash) return
        confirmEmptyTrash()
    }

    function emptyTrash() {
        if (!isManager || !host || !host.emptyTrash) return
        _opSeq = host.emptyTrash()
    }

    function copySelected(paths) {
        if (!isManager || !host || !host.clipboardSet) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        host.clipboardSet("copy", list)
    }

    function cutSelected(paths) {
        if (!isManager || !host || !host.clipboardSet || fixed) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        host.clipboardSet("cut", list)
    }

    function pasteHere(destDir) {
        if (!isManager || !host || !host.pasteInto) return
        const target = destDir || dir
        if (!target) return
        host.pasteInto(target)
    }

    function openTerminal(targetDir) {
        if (!isManager || !host || !host.openTerminal) return
        host.openTerminal(targetDir || dir)
    }

    function openInApp(appId, targetPath) {
        if (!isManager || !host || !host.openInApp || !appId) return
        _opSeq = host.openInApp(appId, targetPath || dir)
    }

    function openInNewWindow(targetPath) {
        if (!isManager || !host || !host.openWindow) return
        host.openWindow(targetPath || dir, "")
    }

    function duplicateSelected(paths) {
        if (!isManager || !host || !host.duplicate) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        _opSeq = host.duplicate(list)
    }

    function makeLink(target) {
        if (!isManager || !host || !host.makeLink) return
        const src = target || focusedPath
        if (!src) return
        _opSeq = host.makeLink(src, dir)
    }

    // what is in another folder, for a column beside this one: besideListed(dir, entries)
    function listBeside(path) {
        if (!host || !path) return
        const seq = host.browse({ dir: path, showHidden: showHidden, sort: sort, sortDesc: sortDesc, dirsFirst: dirsFirst,
                                  onlyDirs: mode === "folder", watch: false, pane: watchKey + "/beside/" + path })
        _besides[seq] = path
    }
    property var _besides: ({})

    function loadSubdirs(path) {
        if (!host || !host.listSubdirs) return
        _subdirsSeq = host.listSubdirs(path || "/")
    }

    function showProperties(path) {
        if (!isManager) return
        const target = path || focusedPath || dir
        if (target) propertiesRequested(target)
    }

    function showOpenWith(path) {
        if (!isManager || !path) return
        openWithRequested(path)
    }

    function undo() {
        if (!isManager || !host || !host.undo || !canUndo) return
        _opSeq = host.undo()
    }

    function redo() {
        if (!isManager || !host || !host.redo || !canRedo) return
        _opSeq = host.redo()
    }

    function mountAndOpen(device) {
        if (!isManager || !host || !host.mountDevice || !device) return
        _mountSeq = host.mountDevice(device)
    }

    function unmountDevice(device, eject) {
        if (!isManager || !host || !host.unmountDevice || !device) return
        _opSeq = host.unmountDevice(device, eject === true)
    }

    function createFile(name) {
        if (!isManager || !host || !host.touch || !name) return
        _opSeq = host.touch(dir, name)
    }

    // ---- Archives and converting (what is possible comes from the daemon: host.formats) ----

    // "gz" for "a.tar.gz"; "" without one
    function extOf(name) {
        const i = String(name || "").lastIndexOf(".")
        return i > 0 ? name.slice(i + 1).toLowerCase() : ""
    }

    function isArchive(entry) {
        return isManager && entry && !entry.is_dir && formats.enter.indexOf(extOf(entry.name)) >= 0
    }

    // An archive by its build only (docx, jar): it has a program of its own
    function hasInside(entry) {
        return isManager && entry && !entry.is_dir && formats.inside.indexOf(extOf(entry.name)) >= 0
    }

    // Unpacks beside the archive; from inside an archive, beside the outermost one
    function extractArchive(path, intoSubdir) {
        if (!isManager || !host || !host.extractJob || !path) return
        host.extractJob(path, archive !== "" ? beside : isList ? path.slice(0, path.lastIndexOf("/")) || "/" : dir, intoSubdir !== false)
    }

    // Takes things out of the archive that is open; nothing chosen = all of it
    function takeOut(paths) {
        if (!isManager || !host || archive === "") return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (list.length > 0) host.transfer("copy", list, beside)
        else host.extractJob(archive, beside, true)
    }

    function compressSelected(paths, format) {
        if (!isManager || !host || !host.compressJob) return
        const list = (paths && paths.length > 0) ? paths : selectedPaths
        if (!list || list.length === 0) return
        const first = list[0].slice(list[0].lastIndexOf("/") + 1)
        const dot = isDirPath(list[0]) ? -1 : first.lastIndexOf(".")
        const base = dir === "/" ? "" : dir
        host.compressJob(list, base + "/" + (dot > 0 ? first.slice(0, dot) : first) + "." + format, format)
    }

    // What all of `list` (entries) can become: [{ to, join }]
    function conversions(list) {
        if (!isManager || !list || list.length === 0 || list.some(e => !e || e.is_dir)) return []
        const exts = list.map(e => extOf(e.name))
        const out = []
        for (const c of formats.convert) {
            if (exts.every(x => c.from.indexOf(x) >= 0) && !out.some(o => o.to === c.to)) out.push(c)
        }
        return out
    }

    function convertSelected(to) {
        if (!isManager || !host || !host.convertJob || selectedPaths.length === 0) return
        host.convertJob(selectedPaths.slice(), to, dir)
    }

    // how: { find, replace, template, start, digits }
    function batchRenameSelected(how) {
        if (!isManager || !host || !host.batchRename) return
        if (!selectedPaths || selectedPaths.length < 2) return
        _opSeq = host.batchRename(selectedPaths, how.find, how.replace, how.template, how.start, how.digits, false)
        _doing[_opSeq] = ["rename", selectedPaths.length]
    }
    // the names that would give, by namesReady() with the number returned here
    function askNames(paths, how) {
        return isManager && host && host.batchRename ? host.batchRename(paths, how.find, how.replace, how.template, how.start, how.digits, true) : 0
    }

    function setTag(paths, tag, on) {
        if (!isManager || !host || !host.setTag || paths.length === 0) return
        _opSeq = host.setTag(paths, tag, on)
    }
    function clearRecent() { if (isManager && host && host.clearRecent) _opSeq = host.clearRecent() }

    // what was chosen goes to a folder that is asked for in the window all programs use for it
    function sendTo(copy) {
        if (!isManager || !host || !host.transfer || selectedPaths.length === 0) return
        const list = selectedPaths.slice()
        FilePick.open({ what: "folder", title: copy ? I18n.tr("Copy to…") : I18n.tr("Move to…"), acceptLabel: copy ? I18n.tr("Copy") : I18n.tr("Move"), start: isList ? "" : dir }, { accepted: path => model.dropOnto(list, path, copy) })
    }

    function dropOnto(sources, destDir, copyMode) {
        if (!isManager || !host || !host.transfer) return
        if (!sources || sources.length === 0 || !destDir) return
        if (sources.indexOf(destDir) >= 0) return
        host.transfer(copyMode ? "copy" : "move", sources, destDir)
    }

    function copyPaths(paths) {
        if (!isManager || !host || !host.copyText) return
        const list = (paths && paths.length > 0) ? paths : (selectedPaths.length > 0 ? selectedPaths : [dir])
        if (!list || list.length === 0) return
        host.copyText(list.join("\n"))
    }

    function inspectNow(path) {
        const target = path || focusedPath
        if (!target || !host) return
        _doInspect(target)
    }

    function beginDrag(sources, copyMode, winX, winY) {
        if (!isManager || !host || !host.beginDrag) return
        const items = []
        for (let i = 0; i < sources.length && items.length < 3; i++) {
            const e = entryByPath(sources[i])
            if (e) {
                items.push({
                    name: e.name || "",
                    icon: e.icon || (e.is_dir ? "folder" : "text-x-generic"),
                    thumb: thumbOf(e.path) || e.thumb || "",
                    is_dir: e.is_dir === true
                })
            }
        }
        host.beginDrag(sources, items, dir, copyMode, winX, winY, model)
    }

    function updateDrag(winX, winY, copyMode) {
        if (!isManager || !host || !host.updateDrag) return
        host.updateDrag(winX, winY, copyMode)
    }

    function setDragTarget(target) {
        if (!isManager || !host || !host.setDragTarget) return
        host.setDragTarget(target)
    }

    function finishDrag(winX, winY, copyMode) {
        if (!isManager || !host || !host.finishDrag) return
        host.finishDrag(winX, winY, copyMode)
    }

    function endDrag() {
        if (!isManager || !host || !host.endDrag) return
        host.endDrag()
    }

    function entryByPath(path) {
        return _entryMap[path] || null
    }

    function _sameEntries(a, b) {
        if (!a || !b || a.length !== b.length) return false
        for (let i = 0; i < a.length; i++) {
            const x = a[i], y = b[i]
            if (x.path !== y.path || x.size !== y.size || x.mtime !== y.mtime || x.is_dir !== y.is_dir || x.thumb !== y.thumb) return false
            const xt = x.tags || [], yt = y.tags || []
            if (xt.length !== yt.length) return false
            for (let t = 0; t < xt.length; t++) if (xt[t] !== yt[t]) return false
        }
        return true
    }

    function cleanup() {
        if (host && host.unwatch && watchKey !== "") {
            host.unwatch(watchKey)
        }
    }

    function requestThumbs(paths) {
        if (!host || !paths || paths.length === 0) return
        const missing = []
        let allInFlight = true
        for (let i = 0; i < paths.length; i++) {
            const p = paths[i]
            if (!_thumbs[p]) {
                missing.push(p)
                if (!_thumbsInFlight[p]) allInFlight = false
            }
        }
        if (missing.length === 0 || allInFlight) return
        const nextFlight = {}
        for (let i = 0; i < missing.length; i++) nextFlight[missing[i]] = true
        _thumbsInFlight = nextFlight
        const sz = thumbSize === "small" ? "normal" : "large"
        host.requestThumbs(missing, sz, videoThumbs, watchKey)
    }

    function _doInspect(path) {
        if (!host) return
        _inspectSeq = host.inspect(path)
    }

    function _doBrowse(resetThumbs) {
        if (!host) return
        loading = true
        error = ""
        if (resetThumbs) { _thumbs = ({}); _thumbsInFlight = ({}) }
        const filterObj = (mode === "folder" || isManager || !activeFilterFn) ? null : activeFilterFn()
        _browseSeq = host.browse({
            dir: dir,
            query: query,
            filter: filterObj,
            onlyDirs: mode === "folder",
            showHidden: showHidden,
            sort: order,
            sortDesc: sortDesc,
            dirsFirst: dirsFirst,
            watch: watchKey === "",
            watchKey: watchKey,
            recursive: recursiveSearch,
            narrow: _narrow()
        })
        if (isManager && host.diskFree && dir !== "" && !isList) {
            _diskSeq = host.diskFree(dir)
        }
    }

    function _listed(msg) {
        if (msg.seq !== model._browseSeq) return
        const key = JSON.stringify([msg.dir || model.dir, model.query, model.order, model.sortDesc, model.dirsFirst, model.showHidden, model.scope, model.since, model.big])
        const again = key === model._shownKey
        // a long search sends what it has found so far; a list that is already whole waits for the whole new one
        const partial = msg.partial === true
        if (partial && again && !model._growing) return
        if (again && model.renamingPath !== "" && model.entryByPath(model.renamingPath)) { model._held = msg; model.loading = partial; return }
        model.loading = partial
        model._growing = partial
        model.error = msg.error || ""
        model.protectedDir = msg.protected === true
        model.archive = msg.archive || ""
        model.beside = msg.beside || ""
        if (msg.dir) {
            if (!msg.select && model.dir !== msg.dir && model.dir.startsWith("/")) model._via[msg.dir] = model.dir
            model.dir = msg.dir
            if (model._histPos >= 0 && model._histPos < model._history.length) {
                model._history[model._histPos] = msg.dir
                // a file in the folder already open is not a step to go back over
                if (msg.select && model._histPos > 0 && model._history[model._histPos - 1] === msg.dir) {
                    model._history = model._history.filter((_, i) => i !== model._histPos)
                    model._histPos -= 1
                }
            }
            if (model.watchKey !== "" && model.host && model.host.watch) {
                model.host.watch(model.watchKey, model.isList ? "" : msg.dir)
            }
        }
        const list = msg.entries || []
        const dm = {}
        const em = {}
        const tm = Object.assign({}, model._thumbs)
        for (let i = 0; i < list.length; i++) {
            const e = list[i]
            em[e.path] = e
            if (e.is_dir) dm[e.path] = true
            if (e.thumb) tm[e.path] = e.thumb
        }
        model._dirMap = dm
        model._entryMap = em
        model._thumbs = tm
        const changed = !again || !model._sameEntries(list, model._all)
        if (changed) {
            const facts = model._factsOf(list)
            const moved = model._viewDir !== model.dir
            if (moved || (model.kindFilter !== "" && !facts.shares.some(s => s.kind === model.kindFilter))) model.kindFilter = ""
            model.facts = facts
            model._all = list
            model._resetPeek(list)
            // an empty search says nothing about the folder: only another folder changes the look
            if (moved) {
                // a walk along the columns stays in them, whatever was chosen in the folders on the way
                const was = model._viewDir, now = model.dir
                const along = was !== "" && (now.startsWith(was === "/" ? "/" : was + "/") || was.startsWith(now === "/" ? "/" : now + "/"))
                model._viewDir = now
                if (model.viewMode !== "columns" || !along) model.viewMode = model._viewFor(now, facts)
            }
            if (again) model.aboutToRefresh()
            model.entries = model._shownOf(list)
            model._dropUnseen()
            if (again) model.refreshed()
        }
        model._shownKey = key
        model.total = msg.total || list.length
        model.truncated = msg.truncated === true

        if (msg.select) model.pendingSelectPath = msg.select
        if (model.pendingSelectPath !== "") {
            const want = model.pendingSelectPath
            const i = model.entries.findIndex(e => e.path === want)
            if (i >= 0 || !partial) model.pendingSelectPath = ""
            if (i >= 0) {
                model.select([want], want, i)
                model.revealRequested(i)
            } else if (msg.select && !model.showHidden && want.slice(want.lastIndexOf("/") + 1).startsWith(".")) {
                // a hidden file asked for by its path
                model.pendingSelectPath = want
                model.setShowHidden(true)
            }
        }
    }
    property Connections _conn: Connections {
        target: model.host
        ignoreUnknownSignals: true       // the dialog's host does not change files and has no signals about it
        function onDirListing(msg) {
            const beside = model._besides[msg.seq]
            if (beside === undefined) { model._listed(msg); return }
            delete model._besides[msg.seq]
            model.besideListed(beside, msg.entries || [])
        }
        function onDirChanged(changedDir) {
            if (changedDir === model.dir) model.refresh()
        }
        function onMetaReady(msg) {
            if (msg.seq !== model._inspectSeq) return
            model.meta = msg.meta || null
        }
        function onThumbReady(seq, path, thumb) {
            if (!path || !thumb) return
            model._thumbs[path] = thumb
            delete model._thumbsInFlight[path]
            model.thumbReady(path, thumb)
        }
        function onPeekReady(seq, items) {
            if (seq !== model._peekSeq) return
            const updated = {}
            let hasDimensions = false
            for (const it of items) {
                it.mtime = model._peekMtime[it.path]
                model._peek[it.path] = it
                delete model._peekInFlight[it.path]
                updated[it.path] = it
                if (it.width > 0 && it.height > 0) hasDimensions = true
            }
            model.peekRev += 1
            model.peekItems(updated, hasDimensions)
            model.peeked()
        }
        function onMkdirResult(msg) {
            if (msg.seq !== model._mkdirSeq) return
            model.mkdirDone(msg.ok === true, msg.path || "", msg.error || "")
            if (msg.ok && msg.path) {
                if (model.isManager) {
                    model.pendingSelectPath = msg.path
                    model.refresh()
                } else {
                    model.navigate(msg.path, true)
                }
            }
        }
        function onBatchNames(msg) { model.namesReady(msg.seq, msg.names || [], msg.error || "") }
        function onOpResult(msg) {
            const doing = model._doing[msg.seq]
            delete model._doing[msg.seq]
            if (doing && msg.ok) model.opDone(doing[0], doing[1])
            if (msg.seq === model._renameSeq) {
                model.renameDone(msg.ok === true, msg.path || "", msg.error || "")
                if (msg.ok && msg.path) {
                    model.pendingSelectPath = msg.path
                    model.refresh()
                }
            } else if (msg.seq === model._mountSeq) {
                if (msg.ok && msg.path) {
                    model.navigate(msg.path, true)
                } else if (!msg.ok && msg.error) {
                    model.opError(msg.error)
                }
            } else if (msg.seq === model._opSeq) {
                if (!msg.ok && msg.error) model.opError(msg.error)
                // an error may come after a part is done
                model.refresh()
            }
        }
        function onDiskFreeResult(msg) {
            if (msg.seq !== model._diskSeq) return
            model.diskFree = msg.free
            model.diskTotal = msg.total
        }
        function onSubdirsReady(msg) {
            if (msg.seq !== model._subdirsSeq) return
            model.subdirsLoaded(msg.dir || "", msg.subdirs || [])
        }
    }
}
