import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The files, both in the file manager and in the dialog a program opens: places on the left, the strip and the page
// (tiles, list or columns) in the middle, what is known about the chosen file on the right.
Item {
    id: root
    required property var picker
    focus: true

    property string promptMode: ""    // "" | "mkdir" | "touch" | "keep" (a search) | "search" (its name)
    property var promptSearch: null
    property string promptError: ""
    property bool quickLookOpen: false
    property string typeBuf: ""

    Timer {
        id: typeTimer
        interval: 900
        onTriggered: root.typeBuf = ""
    }

    function jumpTypeAhead(ch) {
        typeBuf = (typeBuf + ch).toLowerCase()
        typeTimer.restart()
        const list = picker.entries || []
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].name || "").toLowerCase().startsWith(typeBuf)) {
                picker.select([list[i].path], list[i].path, i)
                return
            }
        }
    }

    // Breadcrumb dropdown state
    property real crumbMenuX: 0
    property real crumbMenuY: 0
    property string crumbMenuDir: ""

    readonly property var crumbs: {
        const d = picker.dir || "/"
        if (picker.isList) return [{ name: words.place(d, ""), path: d }]
        const out = []
        let rest = d, acc = ""
        if (picker.trashDir !== "" && (d === picker.trashDir || d.startsWith(picker.trashDir + "/"))) {
            out.push({ name: I18n.tr("Trash"), path: picker.trashDir })
            acc = picker.trashDir
            rest = d.slice(acc.length)
        } else out.push({ name: "/", path: "/" })
        for (const part of rest.split("/").filter(p => p !== "")) {
            acc += "/" + part
            out.push({ name: part, path: acc })
        }
        return out
    }

    function openPathEdit() { strip.editPath() }

    function prompt(mode, text) {
        ctxMenu.close()
        promptError = ""
        promptField.text = text || ""
        promptMode = mode
        promptField.focusNow()
        promptField.selectAll()
    }
    function openMkdir() { if (!(picker.isManager && picker.protectedDir)) prompt("mkdir", "") }
    function openTouch() { if (picker.isManager && !picker.protectedDir) prompt("touch", "") }
    function openRename(entry) {
        if (!picker.isManager || picker.fixed || picker.isTrash) return
        ctxMenu.close()
        if (!entry && (picker.selectedPaths || []).length > 1) openBatchRename()
        else picker.startInlineRename(entry ? entry.path : "")
    }
    function openBatchRename() {
        if (!picker.isManager || picker.fixed) return
        ctxMenu.close()
        batch.start(picker.selectedPaths.slice())
    }

    function submitPrompt() {
        const val = promptField.text.trim()
        if (val === "") return
        if (promptMode === "mkdir") { picker.createFolder(val); return }     // closes when the folder is there
        if (promptMode === "touch") picker.createFile(val)
        else {
            const kept = FileMemory.get("searches", []).slice()
            if (promptMode === "keep") kept.push(Object.assign({ name: val }, promptSearch))
            else if (kept[promptSearch]) kept[promptSearch] = Object.assign({}, kept[promptSearch], { name: val })
            FileMemory.set("searches", kept)
        }
        promptMode = ""
    }
    function keepSearch() {
        promptSearch = { dir: picker.dir, query: picker.query, scope: picker.scope, since: picker.since, big: picker.big }
        prompt("keep", [picker.query, picker.since ? words.said(words.dates, picker.since) : "", picker.big ? words.said(words.sizes, picker.big) : ""].filter(x => x).join(", "))
    }
    function searchMenu(place, x, y) {
        const at = FileMemory.get("searches", []).findIndex(s => JSON.stringify(s) === JSON.stringify(place.search))
        if (at < 0) return
        ctxMenu.show(x, y, [
            { text: I18n.tr("Rename"), icon: "edit-rename", run: () => { promptSearch = at; prompt("search", place.name) } },
            { text: I18n.tr("Take away from here"), icon: "bookmark-remove", run: () => FileMemory.set("searches", FileMemory.get("searches", []).filter((s, i) => i !== at)) }
        ])
    }

    function appendEditorActions(rows, targetPath) {
        const apps = picker.contextApps || []
        if (apps.length === 0) return
        if (apps.length <= 2) {
            for (let i = 0; i < apps.length; i++) {
                const a = apps[i]
                rows.push({
                    text: I18n.tr("Open in %1").arg(a.name),
                    appIcon: a.icon,
                    run: () => picker.openInApp(a.id, targetPath)
                })
            }
        } else {
            const sub = []
            for (let i = 0; i < apps.length; i++) {
                const a = apps[i]
                sub.push({
                    text: a.name,
                    appIcon: a.icon,
                    run: () => picker.openInApp(a.id, targetPath)
                })
            }
            rows.push({
                text: I18n.tr("Open in editor"),
                icon: "applications-development",
                submenu: sub
            })
        }
    }

    function showPlaceContextMenu(place, x, y) {
        if (!picker.isManager || !place) return
        const rows = []
        if (place.mounted !== false && place.path) {
            rows.push({ text: I18n.tr("Open in new tab"), icon: "tab-new", run: () => picker.openInNewTab(place.path) })
            rows.push({ text: I18n.tr("Open in new window"), icon: "window-new", run: () => picker.openInNewWindow(place.path) })
            if (place.group !== "trash") {
                rows.push({ text: I18n.tr("Open in Terminal"), icon: "utilities-terminal", run: () => picker.openTerminal(place.path) })
                appendEditorActions(rows, place.path)
            }
        }
        if (place.group === "bookmark") {
            rows.push({ sep: true })
            rows.push({ text: I18n.tr("Unpin"), icon: "pin-off", run: () => picker.toggleBookmark(place.path) })
        }
        if (place.group === "trash") {
            rows.push({ sep: true })
            rows.push({ text: I18n.tr("Empty Trash"), icon: "user-trash", danger: true, run: () => picker.requestEmptyTrash() })
        }
        if (rows.length === 0) return
        ctxMenu.show(x, y, rows)
    }

    // Rows for archives and for making files of another kind; `list`: the chosen entries
    function appendFileActions(rows, list) {
        const looks = e => picker.isArchive(e) || picker.hasInside(e)
        if (list.length > 0 && list.every(e => picker.isArchive(e))) {
            const each = into => list.forEach(e => picker.extractArchive(e.path, into))
            rows.push({
                text: I18n.tr("Extract"),
                icon: "archive-extract",
                submenu: [
                    { text: I18n.tr("Extract to folder"), icon: "folder-new", run: () => each(true) },
                    { text: I18n.tr("Extract here"), icon: "archive-extract", run: () => each(false) }
                ]
            })
        } else if (list.length === 1 && looks(list[0])) {
            rows.push({ text: I18n.tr("Extract to folder"), icon: "archive-extract", run: () => picker.extractArchive(list[0].path, true) })
        }
        const ways = picker.conversions(list)
        if (ways.length > 0) {
            rows.push({
                text: I18n.tr("Convert to"),
                icon: "document-convert",
                submenu: ways.map(c => ({
                    text: c.to.toUpperCase() + (c.join && list.length > 1 ? " · " + I18n.tr("one file") : ""),
                    icon: "document-new",
                    run: () => picker.convertSelected(c.to)
                }))
            })
        }
        rows.push({
            text: I18n.tr("Compress to"),
            icon: "package-x-generic",
            submenu: picker.formats.pack.map(f => ({ text: "." + f, icon: "package-x-generic", run: () => picker.compressSelected(null, f) }))
        })
    }

    function look(entry) {
        quickLookOpen = true
        picker.inspectNow(entry.path)
    }

    // Inside an archive files are looked at and taken out
    function archiveMenu(entry) {
        const rows = []
        const multi = (picker.selectedPaths || []).length > 1
        if (entry) {
            if (!multi) {
                rows.push({ text: I18n.tr("Open"), icon: "document-open", shortcut: "Enter", run: () => picker.openEntry(entry) })
                if (entry.is_dir || picker.isArchive(entry)) rows.push({ text: I18n.tr("Open in new tab"), icon: "tab-new", run: () => picker.openInNewTab(entry.path) })
                if (!entry.is_dir) {
                    rows.push({ text: I18n.tr("Open with…"), icon: "applications-other", run: () => picker.showOpenWith(entry.path) })
                    rows.push({ text: I18n.tr("Quick look"), icon: "view-preview", shortcut: "Space", run: () => look(entry) })
                }
                rows.push({ sep: true })
            }
            rows.push({ text: I18n.tr("Extract next to the archive"), icon: "archive-extract", run: () => picker.takeOut() })
            rows.push({ text: I18n.tr("Copy"), icon: "edit-copy", shortcut: "Ctrl+C", run: () => picker.copySelected() })
            rows.push({ text: I18n.tr("Copy path"), icon: "edit-copy-path", shortcut: "Ctrl+Shift+C", run: () => picker.copyPaths(multi ? null : [entry.path]) })
        } else {
            rows.push({ text: I18n.tr("Extract everything"), icon: "archive-extract", run: () => picker.extractArchive(picker.archive, true) })
            rows.push({ sep: true })
            rows.push({ text: I18n.tr("Refresh"), icon: "view-refresh", shortcut: "F5", run: () => picker.refresh() })
        }
        if (!multi) {
            rows.push({ sep: true })
            rows.push({ text: I18n.tr("Properties"), icon: "document-properties", shortcut: "Alt+Enter", run: () => picker.showProperties(entry ? entry.path : picker.dir) })
        }
        return rows
    }

    function tagRows(list) {
        return words.tags.map(t => {
            const has = list.length > 0 && list.every(e => (e.tags || []).indexOf(t.id) >= 0)
            return { text: t.text, checkable: true, checked: has, run: () => picker.setTag(list.map(e => e.path), t.id, !has) }
        })
    }

    // What is done every day stands in the menu itself, in three groups; the rest is under "More".
    // `sure`: Shift was held, then there is also the way past the Trash.
    function fileMenu(entry, sure) {
        const p = picker
        const list = (p.selectedPaths || []).map(x => p.entryByPath(x)).filter(e => e)
        const multi = (p.selectedPaths || []).length > 1
        const change = !p.fixed
        const gone = { text: I18n.tr("Delete permanently…"), icon: "edit-delete", shortcut: "Shift+Del", danger: true, run: () => p.requestDeleteSelected() }
        const rows = [], more = []
        if (p.isTrash) {
            if (!multi) rows.push({ text: I18n.tr("Quick look"), icon: "view-preview", shortcut: "Space", run: () => look(entry) })
            rows.push({ text: I18n.tr("Restore"), icon: "edit-undo", run: () => p.restoreSelected() }, { sep: true }, gone)
            if (!multi) rows.push({ sep: true }, { text: I18n.tr("Properties"), icon: "document-properties", shortcut: "Alt+Enter", run: () => p.showProperties(entry.path) })
            return rows
        }
        if (!multi) {
            rows.push({ text: I18n.tr("Open"), icon: "document-open", shortcut: "Enter", run: () => p.openEntry(entry) })
            if (entry.is_dir) {
                rows.push({ text: I18n.tr("Open in new tab"), icon: "tab-new", run: () => p.openInNewTab(entry.path) })
                more.push({ text: I18n.tr("Open in new window"), icon: "window-new", run: () => p.openInNewWindow(entry.path) })
                more.push({ text: I18n.tr("Open with…"), icon: "applications-other", run: () => p.showOpenWith(entry.path) })
                more.push({ text: I18n.tr("Open in Terminal"), icon: "utilities-terminal", run: () => p.openTerminal(entry.path) })
                appendEditorActions(more, entry.path)
            } else {
                rows.push({ text: I18n.tr("Open with…"), icon: "applications-other", run: () => p.showOpenWith(entry.path) })
                if (p.isArchive(entry) && !p.protectedDir) rows.push({ text: I18n.tr("Extract to folder"), icon: "archive-extract", run: () => p.extractArchive(entry.path, true) })
                else rows.push({ text: I18n.tr("Quick look"), icon: "view-preview", shortcut: "Space", run: () => look(entry) })
                if (p.hasInside(entry) || (!p.enterArchives && p.isArchive(entry))) more.push({ text: I18n.tr("Look inside"), icon: "folder", run: () => p.navigate(entry.path, true) })
                if (entry.kind === "text" || entry.kind === "file") appendEditorActions(more, entry.path)
            }
            const up = entry.path.slice(0, entry.path.lastIndexOf("/")) || "/"
            if (up !== p.dir) rows.push({ text: I18n.tr("Show in its folder"), icon: "folder", run: () => p.openAt(up, entry.path) })
            rows.push({ sep: true })
        }
        if (change) rows.push({ text: I18n.trc("edit", "Cut"), icon: "edit-cut", shortcut: "Ctrl+X", run: () => p.cutSelected() })
        rows.push({ text: I18n.tr("Copy"), icon: "edit-copy", shortcut: "Ctrl+C", run: () => p.copySelected() })
        if (change && !multi && entry.is_dir && p.hasClipboard) rows.push({ text: I18n.tr("Paste into folder"), icon: "edit-paste", shortcut: "Ctrl+V", run: () => p.pasteHere(entry.path) })
        if (change) {
            rows.push(multi ? { text: I18n.tr("Rename all…"), icon: "edit-rename", shortcut: "F2", run: () => openBatchRename() }
                            : { text: I18n.tr("Rename"), icon: "edit-rename", shortcut: "F2", run: () => openRename(entry) })
            rows.push({ text: I18n.tr("Move to Trash"), icon: "user-trash", shortcut: "Del", run: () => p.trashSelected() })
            if (sure) rows.push(gone)
        }

        const split = () => { if (more.length > 0 && !more[more.length - 1].sep) more.push({ sep: true }) }
        split()
        if (change) more.push({ text: I18n.tr("Move to…"), icon: "folder", run: () => p.sendTo(false) })
        more.push({ text: I18n.tr("Copy to…"), icon: "edit-copy", run: () => p.sendTo(true) })
        if (!p.protectedDir) {
            more.push({ text: I18n.tr("Duplicate"), icon: "edit-duplicate", shortcut: "Ctrl+D", run: () => p.duplicateSelected() })
            if (!multi) more.push({ text: I18n.tr("Make a link"), icon: "insert-link", shortcut: "Ctrl+M", run: () => p.makeLink(entry.path) })
        }
        more.push({ text: I18n.tr("Copy path"), icon: "edit-copy-path", shortcut: "Ctrl+Shift+C", run: () => multi ? p.copyPaths() : p.copyPaths([entry.path]) })
        split()
        if (!p.protectedDir) appendFileActions(more, list)
        more.push({ text: I18n.tr("Tags"), icon: "tag", submenu: tagRows(list) })
        more.push({ text: I18n.tr("Put on the shelf"), icon: "kvarts-shelf", run: () => Shelf.add((p.selectedPaths || []).slice(), true) })
        if (!multi && entry.is_dir) {
            const bm = p.isBookmarked(entry.path)
            more.push({ text: bm ? I18n.tr("Unpin") : I18n.tr("Pin to Places"), icon: bm ? "pin-off" : "pin", run: () => p.toggleBookmark(entry.path) })
        }
        if (more[more.length - 1].sep) more.pop()
        rows.push({ sep: true }, { text: I18n.trc("menu", "More"), icon: "view-more", submenu: more })
        if (!multi) rows.push({ text: I18n.tr("Properties"), icon: "document-properties", shortcut: "Alt+Enter", run: () => p.showProperties(entry.path) })
        return rows
    }

    // The menu of the empty place, and of the last name of the path
    function folderMenu() {
        const p = picker, rows = []
        if (p.isTrash) {
            rows.push({ text: I18n.tr("Empty Trash"), icon: "user-trash", danger: true, run: () => p.requestEmptyTrash() })
        } else if (p.isList) {
            if (p.dir === "recent:") rows.push({ text: I18n.tr("Clear the list"), icon: "edit-delete", run: () => p.clearRecent() })
        } else {
            if (!p.protectedDir) {
                rows.push({ text: I18n.tr("New folder"), icon: "folder-new", shortcut: "Ctrl+Shift+N", run: () => openMkdir() })
                rows.push({ text: I18n.tr("New file"), icon: "document-new", shortcut: "Ctrl+Alt+N", run: () => openTouch() })
                if (p.hasClipboard) rows.push({ text: I18n.tr("Paste"), icon: "edit-paste", shortcut: "Ctrl+V", run: () => p.pasteHere() })
            }
            if (p.canUndo) rows.push({ text: I18n.tr("Undo") + (p.undoLabel ? " (" + p.undoLabel + ")" : ""), icon: "edit-undo", shortcut: "Ctrl+Z", run: () => p.undo() })
            if (p.canRedo) rows.push({ text: I18n.tr("Redo") + (p.redoLabel ? " (" + p.redoLabel + ")" : ""), icon: "edit-redo", shortcut: "Ctrl+Y", run: () => p.redo() })
            if (rows.length > 0) rows.push({ sep: true })
            const more = [{ text: I18n.tr("Open with…"), icon: "applications-other", run: () => p.showOpenWith(p.dir) }]
            appendEditorActions(more, p.dir)
            more.push({ text: I18n.tr("Copy path"), icon: "edit-copy-path", run: () => p.copyPaths([p.dir]) })
            const pinned = p.isBookmarked(p.dir)
            rows.push({ text: I18n.tr("Open in Terminal"), icon: "utilities-terminal", run: () => p.openTerminal() })
            rows.push({ text: pinned ? I18n.tr("Unpin") : I18n.tr("Pin to Places"), icon: pinned ? "pin-off" : "pin", run: () => p.toggleBookmark(p.dir) })
            rows.push({ text: I18n.trc("menu", "More"), icon: "view-more", submenu: more })
        }
        if (rows.length > 0) rows.push({ sep: true })
        rows.push({ text: I18n.tr("Refresh"), icon: "view-refresh", shortcut: "F5", run: () => p.refresh() })
        if (!p.isList) rows.push({ text: I18n.tr("Properties"), icon: "document-properties", shortcut: "Alt+Enter", run: () => p.showProperties(p.dir) })
        return rows
    }

    function showContextMenu(entry, x, y, sure) {
        if (!picker.isManager) return
        ctxMenu.show(x, y, picker.archive !== "" ? archiveMenu(entry) : entry ? fileMenu(entry, sure === true) : folderMenu())
    }

    Connections {
        target: root.picker
        function onMkdirDone(ok, path, error) {
            if (ok) {
                root.promptMode = ""
                root.promptError = ""
            } else {
                root.promptError = error || I18n.tr("Could not create folder")
            }
        }
        function onSubdirsLoaded(parentDir, subdirs) {
            if (parentDir !== root.crumbMenuDir) return
            root.crumbMenuDir = ""
            const base = parentDir === "/" ? "" : parentDir
            const rows = []
            for (let i = 0; i < (subdirs || []).length; i++) {
                const name = subdirs[i]
                const full = base + "/" + name
                rows.push({
                    text: name,
                    icon: "folder",
                    checked: root.picker.dir === full || root.picker.dir.startsWith(full + "/"),
                    run: () => root.picker.navigate(full, true)
                })
            }
            if (rows.length === 0) rows.push({ text: I18n.tr("No folders inside"), disabled: true })
            ctxMenu.show(root.crumbMenuX, root.crumbMenuY, rows)
        }
    }

    function latinKey(event) {
        if (event.key >= Qt.Key_A && event.key <= Qt.Key_Z) return event.key
        const map = {
            "ф": Qt.Key_A, "и": Qt.Key_B, "с": Qt.Key_C, "в": Qt.Key_D, "у": Qt.Key_E,
            "а": Qt.Key_F, "п": Qt.Key_G, "р": Qt.Key_H, "ш": Qt.Key_I, "о": Qt.Key_J,
            "л": Qt.Key_K, "д": Qt.Key_L, "ь": Qt.Key_M, "т": Qt.Key_N, "щ": Qt.Key_O,
            "з": Qt.Key_P, "й": Qt.Key_Q, "к": Qt.Key_R, "ы": Qt.Key_S, "е": Qt.Key_T,
            "г": Qt.Key_U, "м": Qt.Key_V, "ц": Qt.Key_W, "ч": Qt.Key_X, "н": Qt.Key_Y,
            "я": Qt.Key_Z
        }
        const ch = String(event.text || "").toLowerCase()
        if (map[ch] !== undefined) return map[ch]
        return event.key
    }

    // Keyboard shortcuts inside the file browser (works in both EN and RU layouts)
    Keys.onPressed: event => {
        const ctrl = (event.modifiers & Qt.ControlModifier) !== 0
        const alt = (event.modifiers & Qt.AltModifier) !== 0
        const shift = (event.modifiers & Qt.ShiftModifier) !== 0
        const k = root.latinKey(event)

        if (batch.open || help.open || promptMode !== "") return
        if (event.key === Qt.Key_F1 || (ctrl && (event.key === Qt.Key_Question || event.text === "?"))) { help.open = true; event.accepted = true; return }
        if (ctrl && k === Qt.Key_L) { openPathEdit(); event.accepted = true; return }
        if (ctrl && k === Qt.Key_F) { strip.editFilter(); event.accepted = true; return }
        if (ctrl && k === Qt.Key_H) { picker.setShowHidden(!picker.showHidden); event.accepted = true; return }
        if (ctrl && shift && k === Qt.Key_N) { openMkdir(); event.accepted = true; return }
        if (ctrl && alt && k === Qt.Key_N) { openTouch(); event.accepted = true; return }
        if (ctrl && shift && k === Qt.Key_I && picker.multiple) { picker.invertSelection(); event.accepted = true; return }
        if (ctrl && event.key === Qt.Key_3 && columnsFit) { picker.setViewMode("columns"); event.accepted = true; return }
        if (ctrl && event.key === Qt.Key_1) { picker.setViewMode("grid"); event.accepted = true; return }
        if (ctrl && event.key === Qt.Key_2) { picker.setViewMode("list"); event.accepted = true; return }
        if (ctrl && k === Qt.Key_A && picker.multiple) { picker.selectAll(); event.accepted = true; return }
        if (alt && event.key === Qt.Key_Left) { picker.goBack(); event.accepted = true; return }
        if (alt && event.key === Qt.Key_Up) { picker.goUp(); event.accepted = true; return }
        if (alt && event.key === Qt.Key_Right) { picker.goForward(); event.accepted = true; return }

        if (ctrl && (event.key === Qt.Key_Plus || event.key === Qt.Key_Equal)) { picker.zoomIn(); event.accepted = true; return }
        if (ctrl && event.key === Qt.Key_Minus) { picker.zoomOut(); event.accepted = true; return }
        if (ctrl && event.key === Qt.Key_0) { picker.zoomReset(); event.accepted = true; return }

        if (event.key === Qt.Key_F10 && !shift) { strip.openMore(); event.accepted = true; return }

        if (strip.typing || picker.renamingPath !== "") return
        if (event.key === Qt.Key_Menu || event.key === Qt.Key_F10) { if (view.item) view.item.menuByKey(); event.accepted = true; return }

        if (event.key === Qt.Key_Space && picker.focusedPath !== "") {
            quickLookOpen = !quickLookOpen
            if (quickLookOpen) picker.inspectNow(picker.focusedPath)
            event.accepted = true
            return
        }
        if (event.key === Qt.Key_Escape && quickLookOpen) { quickLookOpen = false; event.accepted = true; return }
        if (event.key === Qt.Key_Escape && ctxMenu.open) { ctxMenu.close(); event.accepted = true; return }
        // step by step: the keys go to the files, the search ends, nothing is chosen, nothing is cut
        if (event.key === Qt.Key_Escape && !root.activeFocus) { root.forceActiveFocus(); event.accepted = true; return }
        if (event.key === Qt.Key_Escape && picker.searching) { strip.clearFilter(); picker.endSearch(); event.accepted = true; return }
        if (event.key === Qt.Key_Escape && picker.isManager && (picker.selectedPaths || []).length > 0) { picker.select([], "", -1); event.accepted = true; return }
        if (event.key === Qt.Key_Escape && picker.isManager && picker.hasClipboard) {
            if (picker.host && picker.host.clipboardSet) picker.host.clipboardSet("", [])
            event.accepted = true
            return
        }
        if (quickLookOpen) {
            const by = event.key === Qt.Key_Right || event.key === Qt.Key_Down ? 1 : event.key === Qt.Key_Left || event.key === Qt.Key_Up ? -1 : 0
            if (by !== 0) { lookStep(by); event.accepted = true; return }
        }
        if (event.key === Qt.Key_F5) { picker.refresh(); event.accepted = true; return }
        if (picker.isManager) {
            if (event.key === Qt.Key_F2 && !picker.isTrash) { openRename(null); event.accepted = true; return }
            if (event.key === Qt.Key_Delete) {
                if (shift) picker.requestDeleteSelected()
                else picker.trashSelected()
                event.accepted = true
                return
            }
            if (ctrl && shift && k === Qt.Key_C) { picker.copyPaths(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_C && !picker.isTrash) { picker.copySelected(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_X && !picker.isTrash) { picker.cutSelected(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_V && !picker.isTrash) { picker.pasteHere(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_D && !picker.isTrash && !picker.protectedDir) { picker.duplicateSelected(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_M && !picker.isTrash && !picker.protectedDir) { picker.makeLink(); event.accepted = true; return }
            if (ctrl && shift && k === Qt.Key_Z) { picker.redo(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_Z) { picker.undo(); event.accepted = true; return }
            if (ctrl && k === Qt.Key_Y) { picker.redo(); event.accepted = true; return }
            if (alt && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) { picker.showProperties(""); event.accepted = true; return }
        }

        if (event.key === Qt.Key_Backspace) { picker.goUp(); event.accepted = true; return }
        const v = view.item
        const last = picker.entries.length - 1
        const go = {
            [Qt.Key_Return]: () => v.activateFocused(), [Qt.Key_Enter]: () => v.activateFocused(),
            [Qt.Key_Up]: () => v.step(0, -1, shift), [Qt.Key_Down]: () => v.step(0, 1, shift),
            [Qt.Key_PageUp]: () => v.page(-1, shift), [Qt.Key_PageDown]: () => v.page(1, shift),
            [Qt.Key_Home]: () => v.choose(0, shift), [Qt.Key_End]: () => v.choose(last, shift)
        }
        if (viewNow !== "list") {
            go[Qt.Key_Left] = () => v.step(-1, 0, shift)
            go[Qt.Key_Right] = () => v.step(1, 0, shift)
        }
        if (v && go[event.key]) { go[event.key](); event.accepted = true; return }

        // Type-ahead jump to matching filename
        if (!ctrl && !alt && event.text && event.text.length === 1 && event.text >= " " && event.key !== Qt.Key_Space) {
            jumpTypeAhead(event.text)
            event.accepted = true
        }
    }

    Words { id: words }

    readonly property var sideKept: FileMemory.get("side", {})
    property real sideDragged: 0                 // while its edge is held
    readonly property real sideMost: Math.max(180, Math.min(420, width * 0.4))
    readonly property real sideWidth: picker.sideHidden ? 0 : picker.paneSplit || width < 760 ? 180 : Math.max(160, Math.min(sideMost, sideDragged || sideKept.width || 228))     // the window asks for it too
    readonly property real stripHeight: strip.height + conditions.height + ruler.height
    readonly property bool columnsFit: !picker.paneSplit && page.width >= 420
    readonly property bool detailsFit: !picker.paneSplit && width > 1000
    readonly property string viewNow: picker.viewMode === "columns" && !columnsFit ? "list" : picker.viewMode
    // a tab opened under a file in the hand may want another view: that waits for the drop, as the view
    // on screen holds the press that carries the file
    property string viewShown: ""
    readonly property bool viewHeld: picker.isManager && picker.dragActive
    function showView() { if (!viewHeld) viewShown = viewNow }
    onViewNowChanged: showView()
    onViewHeldChanged: Qt.callLater(showView)    // not from inside the release that ends the drag

    function lookStep(by) {
        const at = picker.entries.findIndex(e => e.path === picker.focusedPath)
        const e = picker.entries[Math.max(0, Math.min(picker.entries.length - 1, at + by))]
        if (!e) return
        if (view.item) view.item.choose(picker.entries.indexOf(e), false)
        picker.inspectNow(e.path)
    }
    function sortRows() {
        return ["name", "mtime", "size", "kind"].map(f => ({
            text: words.sorted(f), checked: picker.sort === f,
            run: () => picker.setSort(f, picker.sort === f ? !picker.sortDesc : f === "mtime" || f === "size")
        }))
    }
    // what can be put on the strip as a button
    readonly property var buttons: [
        { id: "folder", icon: "folder-new", tip: I18n.tr("New folder"), shortcut: "Ctrl+Shift+N", enabled: !picker.protectedDir && !picker.isTrash, run: () => openMkdir() },
        { id: "undo", icon: "edit-undo", tip: I18n.tr("Undo"), shortcut: "Ctrl+Z", enabled: picker.canUndo, run: () => picker.undo() },
        { id: "terminal", icon: "utilities-terminal", tip: I18n.tr("Open in Terminal"), enabled: !picker.isList && picker.archive === "", run: () => picker.openTerminal() },
        { id: "hidden", icon: "view-hidden", tip: I18n.tr("Show hidden files"), shortcut: "Ctrl+H", chosen: picker.showHidden, run: () => picker.setShowHidden(!picker.showHidden) },
        { id: "split", icon: "split", tip: I18n.tr("Two folders side by side"), shortcut: "F3", chosen: picker.paneSplit, run: () => picker.splitRequested() },
        { id: "details", icon: "side-details", tip: I18n.tr("Details of the file"), chosen: picker.showPreview, enabled: detailsFit, run: () => picker.setShowPreview(!picker.showPreview) }
    ]
    readonly property var onStrip: picker.isManager ? FileMemory.get("strip", []) : []
    function moreRows() {
        const rows = [], p = picker
        const can = !(p.isManager && (p.protectedDir || p.isTrash))
        if (can) rows.push({ text: I18n.tr("New folder"), icon: "folder-new", shortcut: "Ctrl+Shift+N", run: () => openMkdir() })
        if (can && p.isManager) rows.push({ text: I18n.tr("New file"), icon: "document-new", shortcut: "Ctrl+Alt+N", run: () => openTouch() })
        if (p.isManager) rows.push({ text: I18n.tr("New tab"), icon: "tab-new", shortcut: "Ctrl+T", run: () => p.openInNewTab(p.dir) })
        rows.push({ sep: true })
        if (strip.tight) rows.push({ text: I18n.tr("View"), icon: "view-grid", submenu: [["grid", I18n.tr("Tiles"), "Ctrl+1"], ["list", I18n.tr("List"), "Ctrl+2"]]
            .concat(columnsFit ? [["columns", I18n.trc("view", "Columns"), "Ctrl+3"]] : []).map(v => ({ text: v[1], shortcut: v[2], checked: viewNow === v[0], run: () => p.setViewMode(v[0]) })) })
        rows.push({ text: I18n.tr("Sort"), icon: "view-list-details", submenu: sortRows() })
        if (viewNow === "grid") rows.push({ text: I18n.tr("Size of the tiles"), icon: "view-grid", submenu: [["small", I18n.tr("Small")], ["medium", I18n.tr("Medium")], ["large", I18n.tr("Large")]].map(s => ({ text: s[1], checked: p.thumbSize === s[0], run: () => p.setThumbSize(s[0]) })) })
        rows.push({ text: I18n.tr("Show hidden files"), shortcut: "Ctrl+H", checkable: true, checked: p.showHidden, run: () => p.setShowHidden(!p.showHidden) })
        rows.push({ text: I18n.tr("Details of the file"), checkable: true, checked: p.showPreview && detailsFit, disabled: !detailsFit, run: () => p.setShowPreview(!p.showPreview) })
        if (p.isManager) {
            rows.push({ text: I18n.tr("Two folders side by side"), shortcut: "F3", checkable: true, checked: p.paneSplit, run: () => p.splitRequested() })
            rows.push({ text: I18n.tr("Buttons on the strip"), icon: "pin", submenu: buttons.map(b => ({
                text: b.tip, checkable: true, checked: onStrip.indexOf(b.id) >= 0,
                run: () => FileMemory.set("strip", buttons.map(x => x.id).filter(id => (onStrip.indexOf(id) >= 0) !== (id === b.id)))
            })) })
        }
        rows.push({ sep: true })
        if (p.multiple) rows.push({ text: I18n.tr("Choose the other files"), icon: "object-select", shortcut: "Ctrl+Shift+I", run: () => p.invertSelection() })
        rows.push({ text: I18n.tr("Refresh"), icon: "view-refresh", shortcut: "F5", run: () => p.refresh() })
        rows.push({ text: I18n.tr("Keys"), icon: "document-properties", shortcut: "F1", run: () => help.open = true })
        return rows
    }

    Rectangle { anchors.fill: parent; color: Theme.paper }

    Side {
        id: side
        visible: !root.picker.sideHidden
        width: root.sideWidth; height: parent.height
        picker: root.picker; say: words
        onPlaceContextRequested: (place, gx, gy) => root.showPlaceContextMenu(place, gx, gy)
        onSearchContextRequested: (place, gx, gy) => root.searchMenu(place, gx, gy)
        onLeave: root.forceActiveFocus()
    }
    DragHandle {
        visible: side.visible && !root.picker.paneSplit && root.width >= 760
        x: root.sideWidth - 4; height: parent.height
        line: true
        value: root.sideWidth; min: 160; max: root.sideMost
        onResized: v => root.sideDragged = v
        onReleased: {
            if (root.sideDragged > 0) FileMemory.set("side", Object.assign({}, root.sideKept, { width: Math.round(root.sideDragged) }))
            root.sideDragged = 0
        }
    }

    Item {
        id: page
        opacity: root.picker.sideTarget ? 0.82 : 1      // the keys are in the other folder
        anchors { left: parent.left; leftMargin: root.sideWidth; right: details.left; top: parent.top; bottom: parent.bottom }

        Strip {
            id: strip
            z: 2
            width: parent.width
            picker: root.picker; crumbs: root.crumbs; say: words
            columnsFit: root.columnsFit
            extras: root.buttons.filter(b => root.onStrip.indexOf(b.id) >= 0)
            onExtraPressed: id => root.buttons.find(b => b.id === id).run()
            onLeave: root.forceActiveFocus()
            onMoreRequested: (gx, gy) => { const p = root.mapFromItem(null, gx, gy); ctxMenu.show(p.x, p.y, root.moreRows()) }
            onHiddenRequested: (list, gx, gy) => {
                const p = root.mapFromItem(null, gx, gy)
                ctxMenu.show(p.x, p.y, list.map(c => ({ text: c.name, icon: "folder", run: () => root.picker.navigate(c.path, true) })))
            }
            onHereRequested: (gx, gy) => {
                const p = root.mapFromItem(null, gx, gy)
                const rows = root.picker.isManager ? (root.picker.archive !== "" ? root.archiveMenu(null) : root.folderMenu()) : []
                ctxMenu.show(p.x, p.y, rows.concat(rows.length ? [{ sep: true }] : [], [{ text: I18n.tr("Type the path"), icon: "edit-rename", shortcut: "Ctrl+L", run: () => root.openPathEdit() }]))
            }
            onInsideRequested: (dir, gx, gy) => {
                const p = root.mapFromItem(null, gx, gy)
                root.crumbMenuX = p.x; root.crumbMenuY = p.y; root.crumbMenuDir = dir
                root.picker.loadSubdirs(dir)
            }
        }
        Conditions {
            id: conditions
            property bool asking: false            // one of its menus is open
            visible: strip.finding || asking || root.picker.searching
            z: 1
            anchors { left: parent.left; right: parent.right; top: strip.bottom }
            height: visible ? 40 : 0
            picker: root.picker; say: words
            onMenuRequested: (rows, gx, gy) => { const p = root.mapFromItem(null, gx, gy); ctxMenu.show(p.x, p.y, rows); asking = true }
            onKeepRequested: root.keepSearch()
        }
        // which part of the page is seen
        Item {
            id: ruler
            anchors { left: parent.left; right: parent.right; top: conditions.bottom }
            height: 9
            TickRuler {
                x: 14; width: parent.width - 28; height: 6
                tick: 5; gap: 6; major: 0; marked: false
                readonly property real tall: view.item ? Math.max(1, view.item.tall) : 1
                from: view.item ? Math.min(1, view.item.scroll / tall) : 0
                value: view.item ? Math.min(1, (view.item.scroll + view.height) / tall) : 1
                color: Theme.dim; track: Theme.line
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
        }

        Item {
            id: files
            anchors { left: parent.left; right: parent.right; top: ruler.bottom; bottom: parent.bottom }
            clip: true

            Loader {
                id: view
                anchors.fill: parent
                sourceComponent: root.viewShown === "grid" ? tiles : root.viewShown === "columns" ? columns : root.viewShown === "list" ? list : null
                Component.onCompleted: root.showView()
            }
            // Native Wayland drag: carries the files out of the window, with the drag card as its picture
            ExternalDrag { id: extDrag }
            Component { id: tiles; TileView { picker: root.picker; say: words; carrier: extDrag; onContextRequested: (e, x, y) => root.menuAt(e, x, y); onMenuRequested: (rows, x, y) => { const p = view.mapToItem(root, x, y); ctxMenu.show(p.x, p.y, rows) }; onSortRequested: (x, y) => { const p = view.mapToItem(root, x, y); ctxMenu.show(p.x, p.y, root.sortRows()) } } }
            Component { id: list; RowView { picker: root.picker; say: words; carrier: extDrag; onContextRequested: (e, x, y) => root.menuAt(e, x, y); onMenuRequested: (rows, x, y) => { const p = view.mapToItem(root, x, y); ctxMenu.show(p.x, p.y, rows) } } }
            Component { id: columns; ColumnsView { picker: root.picker; say: words; carrier: extDrag; onContextRequested: (e, x, y) => root.menuAt(e, x, y) } }

            Column {      // nothing to show
                readonly property bool trash: root.picker.isManager && root.picker.isTrash && !root.picker.searching && root.picker.error === ""
                visible: !paneHint.visible && (root.picker.error !== "" || (!root.picker.loading && root.picker.entries.length === 0))
                anchors.centerIn: parent
                width: Math.min(340, parent.width - 48)
                spacing: 8
                Loader {
                    anchors.horizontalCenter: parent.horizontalCenter
                    active: parent.visible && parent.trash && files.height > 420
                    visible: active
                    sourceComponent: Halftone { width: 236; height: 236; source: Qt.resolvedUrl("empty-trash.png") }
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                    text: root.picker.error !== "" ? I18n.tr("This folder does not open") : root.picker.searching ? I18n.tr("Nothing found") : parent.trash ? I18n.tr("The Trash is empty") : root.picker.dir === "recent:" ? I18n.tr("No recent files yet") : root.picker.isList ? I18n.tr("Nothing has this tag") : I18n.tr("Nothing here")
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; visible: text !== ""
                    text: root.picker.error !== "" ? root.picker.error : root.picker.searching ? (root.picker.query !== "" ? I18n.tr("No name here has “%1” in it.").arg(root.picker.query) : I18n.tr("Nothing here fits these conditions.")) : parent.trash ? I18n.tr("What you delete is kept here until you empty the Trash.") : root.picker.dir === "recent:" ? I18n.tr("Files you open from here will be listed.") : root.picker.isList ? I18n.tr("Put it on a file from its menu, under More.") : ""
                    color: root.picker.error !== "" ? Theme.redBright : Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
            }
            // Type-ahead indicator pill
            Surface {
                visible: root.typeBuf !== ""
                z: 35
                anchors { right: parent.right; bottom: parent.bottom; margins: 12 }
                width: typeTxt.implicitWidth + 16
                height: 24
                material: "tip"
                border.color: Theme.accent
                Text {
                    id: typeTxt
                    anchors.centerIn: parent
                    text: root.typeBuf
                    color: Theme.inkBright
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fNote
                }
            }

            // External Wayland DropArea (drop files from other apps into current folder)
            DropArea {
                id: extDrop
                anchors.fill: parent
                enabled: root.picker.isManager && !root.picker.protectedDir && !root.picker.isTrash
                onEntered: drag => {
                    if (drag.hasUrls) drag.accept(Qt.CopyAction)
                    else drag.accepted = false
                }
                onDropped: drop => {
                    if (!drop.hasUrls) return
                    const paths = []
                    for (let i = 0; i < drop.urls.length; i++) {
                        const u = String(drop.urls[i] || "")
                        if (u.startsWith("file://")) {
                            paths.push(decodeURIComponent(u.slice(7)))
                        }
                    }
                    if (paths.length > 0) {
                        // our own drag that went out (over the shelf, say) and came back: what lies here already stays
                        // as it is, a second one only with Ctrl
                        const here = root.picker.dir.replace(/\/+$/, "") + "/"
                        const news = extDrag.busy && !extDrag.copy ? paths.filter(p => p !== here + p.split("/").pop()) : paths
                        if (news.length > 0) root.picker.dropOnto(news, root.picker.dir, true)
                        drop.accept(Qt.CopyAction)
                    }
                }
            }

            Rectangle {     // own: an outline, not a plate
                visible: extDrop.containsDrag
                anchors.fill: parent
                z: 41
                color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14)
                border.width: 2
                border.color: Theme.accent
            }

            // Cross-pane drop highlight (window-space detection in FileManagerWindow)
            Rectangle {     // own: an outline, not a plate
                id: paneHint
                visible: root.picker.isManager && root.picker.dragActive && root.picker.dragSourceDir !== root.picker.dir && !root.picker.protectedDir && !root.picker.isTrash
                readonly property bool activeDrop: root.picker.dragTarget !== null && root.picker.dragTarget.path === root.picker.dir
                anchors.fill: parent
                z: 40
                color: activeDrop ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : Theme.scrim(0.05)
                border.width: activeDrop ? 2 : 1
                border.color: activeDrop ? Theme.accent : Theme.line

                Text {
                    anchors.centerIn: parent
                    text: (root.picker.dragCopy ? I18n.tr("Drop here to copy (%1)") : I18n.tr("Drop here to move (%1)")).arg((root.picker.dragSources || []).length)
                    color: Theme.inkBright
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fTitle
                    font.weight: Font.Medium
                }
            }
        }
    }

    Loader {
        id: details
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        width: active ? 284 : 0
        active: root.detailsFit && root.picker.showPreview
        sourceComponent: Details {
            picker: root.picker; say: words
            onRenameRequested: root.openBatchRename()
            onMenuRequested: (rows, x, y) => { const p = details.mapToItem(root, x, y); ctxMenu.show(p.x, p.y, rows) }
            onLookRequested: { root.quickLookOpen = true; root.picker.inspectNow(root.picker.focusedPath) }
        }
    }

    Loader {
        anchors.fill: parent
        z: 60
        active: root.quickLookOpen
        sourceComponent: QuickLook {
            picker: root.picker; say: words
            onClosed: { root.quickLookOpen = false; root.forceActiveFocus() }
            onStepped: by => root.lookStep(by)
        }
    }

    function menuAt(entry, x, y) {
        const p = view.mapToItem(root, x, y)
        showContextMenu(entry, p.x, p.y, view.item && view.item.sure === true)
    }

    // the side buttons of a mouse work everywhere in the window
    MouseArea {
        anchors.fill: parent
        z: 100
        acceptedButtons: Qt.BackButton | Qt.ForwardButton
        onClicked: mouse => {
            if (mouse.button === Qt.BackButton) root.picker.goBack()
            else if (mouse.button === Qt.ForwardButton) root.picker.goForward()
        }
    }

    Modal {
        id: ask
        anchors.fill: parent
        z: 58
        open: root.promptMode !== ""
        cardWidth: 380
        title: ({ mkdir: I18n.tr("New folder"), touch: I18n.tr("New file"), keep: I18n.tr("Keep the search"), search: I18n.tr("Rename the search") })[root.promptMode] || ""
        onDismissed: root.promptMode = ""
        Field {
            id: promptField
            width: parent.width
            name: placeholder
            placeholder: root.promptMode === "mkdir" ? I18n.tr("Folder name") : root.promptMode === "touch" ? I18n.tr("File name") : I18n.tr("Name of the search")
            onAccepted: root.submitPrompt()
        }
        Text {
            visible: root.promptError !== ""
            width: parent.width; wrapMode: Text.Wrap
            text: root.promptError; color: Theme.redBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        buttons: [
            TextButton { text: I18n.tr("Cancel"); onClicked: root.promptMode = "" },
            TextButton {
                text: root.promptMode === "keep" ? I18n.trc("search", "Keep") : root.promptMode === "search" ? I18n.tr("Rename") : I18n.tr("Create")
                on: true; enabled: promptField.text.trim() !== ""
                onClicked: root.submitPrompt()
            }
        ]
    }
    BatchRename { id: batch; anchors.fill: parent; z: 58; picker: root.picker }
    KeysHelp { id: help; anchors.fill: parent; z: 58 }

    // Cascading right-click & breadcrumb dropdown menu (shared Kvarts.Controls.PopupMenu)
    PopupMenu {
        id: ctxMenu
        anchors.fill: parent
        maxWidth: 380
        onClosed: { conditions.asking = false; if (root.promptMode === "" && !batch.open && !help.open) root.forceActiveFocus() }
    }
}
