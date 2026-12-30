import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Full file manager window wrapping the exact same browser package (`pkg.file-picker`) as FileWindow.
// Owns tabs, the split switch, the status line, the job progress and the questions (conflict, delete, properties,
// open with). All of it is drawn with the shared Kvarts.Controls (docs/DESIGN.md): flat, a hairline, inverted choice.
FloatingWindow {
    id: win
    property string builtin
    property var winSpec

    title: activeModel ? (tabTitle(activeModel.dir) + " — " + I18n.tr("Files")) : I18n.tr("Files")
    color: "transparent"
    implicitWidth: 1180
    implicitHeight: 760
    minimumSize: Qt.size(680, 440)

    property var tabs: []
    property int activeTab: 0
    property int _tabSeq: 0
    property bool splitOpen: false
    property real splitLeftW: -1          // width of the left pane while dragging; -1 = half and half
    property var splitModel: null
    // what the views read: a view goes a moment after its model is let go, and must not see null on the way
    property var shownPrimary: null
    property var shownSplit: null
    onPrimaryModelChanged: if (primaryModel) shownPrimary = primaryModel
    onSplitModelChanged: if (splitModel) shownSplit = splitModel
    property int activePane: 0
    readonly property var primaryModel: (activeTab >= 0 && activeTab < tabs.length) ? tabs[activeTab] : null
    readonly property var activeModel: (splitOpen && activePane === 1 && splitModel) ? splitModel : primaryModel

    property string statusError: ""
    property var pendingDeletePaths: []
    property bool pendingEmptyTrash: false
    property bool conflictApplyAll: false

    // Properties dialog state
    property bool propsOpen: false
    property bool propsLoading: false
    property var propsData: null
    // its own property: the data comes again while a folder is counted, the tabs must not be built again each time
    readonly property bool propsIsFile: propsData !== null && !propsData.is_dir
    Component.onDestruction: _stopProps()
    property string propsTab: "general"
    property int _propsSeq: 0
    property int _chmodSeq: 0
    property bool hashLoading: false
    property string hashSha256: ""
    property string hashMd5: ""
    property string hashCopied: ""
    property int _hashSeq: 0

    onPropsTabChanged: {
        if (propsTab === "checksums" && propsData && !propsData.is_dir && hashSha256 === "" && !hashLoading) {
            hashLoading = true
            _hashSeq = FileManagerHost.fileHash(propsData.path)
        }
    }

    Timer {
        id: hashCopyTimer
        interval: 1400
        onTriggered: win.hashCopied = ""
    }

    // Transfer progress popover state
    property bool transferOpen: false

    // Open With dialog state
    property bool openWithOpen: false
    property bool openWithLoading: false
    property string openWithPath: ""
    property string openWithMime: ""
    property var openWithList: []
    property bool openWithSetDefault: false
    property bool openWithShowAll: false
    property string openWithQuery: ""
    property int _openWithSeq: 0
    property int _openWithRunSeq: 0

    readonly property var openWithRecommended: (openWithList || []).filter(a => a.recommended !== false)
    readonly property var openWithVisibleList: {
        const all = openWithList || []
        const q = (openWithQuery || "").trim().toLowerCase()
        if (q !== "") {
            return all.filter(a =>
                (a.name || "").toLowerCase().indexOf(q) >= 0 ||
                (a.desktop_id || "").toLowerCase().indexOf(q) >= 0
            )
        }
        if (openWithShowAll || openWithRecommended.length === 0) return all
        return openWithRecommended
    }

    readonly property var activeJobList: {
        const map = FileManagerHost.activeJobs || ({})
        const out = []
        for (const k in map) out.push(map[k])
        return out
    }
    readonly property var currentJob: activeJobList.length > 0 ? activeJobList[0] : null
    readonly property var conflict: FileManagerHost.conflict
    readonly property var locked: FileManagerHost.locked
    onLockedChanged: {
        lockedField.text = ""
        if (locked) lockedField.focusNow()
        else focusActivePane()
    }
    readonly property bool conflictFolders: conflict !== null && conflict.src_is_dir === true && conflict.dst_is_dir === true
    readonly property bool conflictMixed: conflict !== null && (conflict.src_is_dir === true) !== (conflict.dst_is_dir === true)
    // A file in the hand is this window's own: the other windows of the process would read the same coordinates
    readonly property bool carrying: FileManagerHost.dragActive && FileManagerHost.dragOwner !== null
        && (tabs.indexOf(FileManagerHost.dragOwner) >= 0 || FileManagerHost.dragOwner === splitModel)

    // "Apply to all" said about folders must not silently carry over to files
    onConflictChanged: conflictApplyAll = false

    // what the package says about itself: how wide its list of places is, how tall the strip over the files
    readonly property real sideWidth: look.obj && look.obj.sideWidth !== undefined ? look.obj.sideWidth : 185
    readonly property real stripHeight: look.obj && look.obj.stripHeight !== undefined ? look.obj.stripHeight : Theme.headH
    // beside another folder a model is narrower, and the list of places acts on the one that has the keys
    Binding { target: win.primaryModel; when: win.primaryModel !== null; property: "paneSplit"; value: win.splitOpen }
    Binding { target: win.primaryModel; when: win.primaryModel !== null; property: "sideTarget"; value: win.splitOpen && win.activePane === 1 ? win.splitModel : null }

    function tabTitle(dir) {
        if (!dir || dir === "/") return "/"
        if (primaryModel && dir === primaryModel.trashDir) return I18n.tr("Trash")
        if (dir === "recent:") return I18n.tr("Recents")
        if (dir.startsWith("tag:")) return ({ red: I18n.trc("tag", "Red"), orange: I18n.trc("tag", "Orange"), yellow: I18n.trc("tag", "Yellow"), green: I18n.trc("tag", "Green"),
                                              blue: I18n.trc("tag", "Blue"), purple: I18n.trc("tag", "Purple"), grey: I18n.trc("tag", "Grey") })[dir.slice(4)] || dir
        const idx = dir.lastIndexOf("/")
        return idx >= 0 ? dir.slice(idx + 1) : dir
    }

    // The size of a big folder is counted while its properties are open, and only then
    function _stopProps() {
        if (_propsSeq > 0) FileManagerHost.propsStop(_propsSeq)
        _propsSeq = 0
    }
    function _loadProps(path) {
        _stopProps()
        _propsSeq = FileManagerHost.props(path)
    }
    function folderSizeText(p) {
        if (p.virtual_fs) return I18n.tr("takes no disk space (made by the system)")
        return formatBytes(p.total_size) + " · " + I18n.tr("%1 items").arg(p.item_count)
            + (p.counting ? " · " + I18n.tr("counting…") : "")
            + (p.unreadable > 0 ? " · " + I18n.tr("no access to folders: %1").arg(p.unreadable) : "")
    }

    function formatBytes(bytes) {
        if (!(bytes >= 0)) return ""
        if (bytes < 1024) return I18n.tr("%1 B").arg(bytes)
        const units = [I18n.tr("%1 KB"), I18n.tr("%1 MB"), I18n.tr("%1 GB"), I18n.tr("%1 TB")]
        let v = bytes / 1024
        let u = 0
        while (v >= 1000 && u < units.length - 1) { v /= 1024; u += 1 }
        return units[u].arg(v.toLocaleString(Qt.locale(I18n.lang), "f", v >= 10 ? 0 : 1))
    }

    function addTab(startDir, selectPath) {
        _tabSeq += 1
        const key = "w" + (winSpec ? winSpec.id : 0) + "_t" + _tabSeq
        const m = tabComp.createObject(win, {
            host: FileManagerHost,
            watchKey: key,
            isManager: true,
            mode: "manage",
            multiple: true,
            pendingSelectPath: selectPath || ""
        })
        const list = tabs.slice()
        list.push(m)
        tabs = list
        activeTab = list.length - 1
        m.navigate(startDir || Quickshell.env("HOME") || "/", false)
    }

    function closeTab(idx) {
        if (idx < 0 || idx >= tabs.length) return
        if (tabs.length <= 1) {
            win.close()
            return
        }
        const removed = tabs[idx]
        closedTabs = closedTabs.concat([removed.dir]).slice(-10)
        const list = tabs.slice()
        list.splice(idx, 1)
        tabs = list
        if (activeTab >= list.length) activeTab = list.length - 1
        removed.cleanup()
        removed.destroy(1000)
    }

    // the tab that was closed last comes back
    property var closedTabs: []
    function reopenTab() {
        if (closedTabs.length === 0) return
        const dir = closedTabs[closedTabs.length - 1]
        closedTabs = closedTabs.slice(0, -1)
        addTab(dir, "")
    }

    // ---- what was done is told, and only here: in the window that has the keys (or the only one)
    readonly property bool tells: frame.Window.active || FileManagerHost.windows.length < 2
    property string _told: ""
    // the way back is offered only when it leads back from this very thing (a copy that replaced files has none)
    Timer {
        id: tell
        interval: 200
        onTriggered: {
            const back = FileManagerHost.canUndo && Date.now() - FileManagerHost.undoAt < 1200
            notice.say(win._told, back ? I18n.tr("Undo") : "", "Ctrl+Z")
        }
    }
    function told(words) { if (tells && words !== "") { _told = words; tell.restart() } }

    function toggleSplit() {
        if (splitOpen) {
            const oldSplit = splitModel
            splitOpen = false
            activePane = 0
            splitModel = null
            // a model leaves after its view: the view still reads it while it goes
            if (oldSplit) {
                oldSplit.cleanup()
                oldSplit.destroy(1000)
            }
            return
        }
        _tabSeq += 1
        const key = "w" + (winSpec ? winSpec.id : 0) + "_s" + _tabSeq
        const startDir = primaryModel ? primaryModel.dir : (Quickshell.env("HOME") || "/")
        const m = tabComp.createObject(win, {
            host: FileManagerHost,
            watchKey: key,
            isManager: true,
            mode: "manage",
            multiple: true,
            paneSplit: true,
            sideHidden: true
        })
        splitModel = m
        splitOpen = true
        activePane = 1
        m.navigate(startDir, false)
    }

    Component {
        id: tabComp
        FileBrowserModel {
            onOpError: msg => {
                win.statusError = msg
                errTimer.restart()
            }
            onOpDone: (what, count) => win.told(what === "trash" ? I18n.trn("{n} file moved to Trash", "{n} files moved to Trash", count)
                : what === "rename" ? I18n.trn("{n} file renamed", "{n} files renamed", count)
                : what === "restore" ? I18n.trn("{n} file put back", "{n} files put back", count)
                : what === "delete" ? I18n.trn("{n} file deleted for good", "{n} files deleted for good", count) : "")
            onOpenInNewTabRequested: path => win.addTab(path, "")
            onSplitRequested: win.toggleSplit()
            onConfirmPermanentDelete: paths => {
                win.pendingEmptyTrash = false
                win.pendingDeletePaths = paths || []
            }
            onConfirmEmptyTrash: {
                win.pendingDeletePaths = []
                win.pendingEmptyTrash = true
            }
            onPropertiesRequested: path => {
                win.propsData = null
                win.propsLoading = true
                win.propsOpen = true
                win.propsTab = "general"
                win.hashLoading = false
                win.hashSha256 = ""
                win.hashMd5 = ""
                win._loadProps(path)
            }
            onOpenWithRequested: path => {
                win.openWithPath = path
                win.openWithMime = ""
                win.openWithList = []
                win.openWithSetDefault = false
                win.openWithShowAll = false
                win.openWithQuery = ""
                win.openWithLoading = true
                win.openWithOpen = true
                win._openWithSeq = FileManagerHost.openWithList(path)
                owSearch.text = ""
                owSearch.focusNow()
            }
        }
    }

    Connections {
        target: FileManagerHost
        function onPropsReady(msg) {
            if (msg.seq !== win._propsSeq) return
            win.propsLoading = false
            if (msg.error) {
                win.propsOpen = false
                win.statusError = msg.error
                errTimer.restart()
            } else {
                win.propsData = msg.props || null
            }
        }
        function onOpenWithApps(msg) {
            if (msg.seq !== win._openWithSeq) return
            win.openWithLoading = false
            win.openWithMime = msg.mime || ""
            win.openWithList = msg.apps || []
        }
        function onFileHashReady(msg) {
            if (msg.seq !== win._hashSeq) return
            win.hashLoading = false
            if (msg.error) {
                win.statusError = msg.error
                errTimer.restart()
            } else {
                win.hashSha256 = msg.sha256 || ""
                win.hashMd5 = msg.md5 || ""
            }
        }
        function onJobFinished(msg) {
            if (msg.state === "error" && msg.error) {
                win.statusError = msg.error
                errTimer.restart()
            } else if (msg.state === "done") {
                const n = Math.max(1, msg.total_files || msg.done_files || 1)
                win.told(msg.op === "move" ? I18n.trn("{n} file moved", "{n} files moved", n) : msg.op === "copy" ? I18n.trn("{n} file copied", "{n} files copied", n)
                    : msg.op === "extract" ? I18n.tr("Extracted") : msg.op === "compress" ? I18n.tr("Compressed") : msg.op === "convert" ? I18n.tr("Converted") : "")
            }
            if (win.activeModel) win.activeModel.refresh()
            if (win.splitModel) win.splitModel.refresh()
        }
        function onOpResult(msg) {
            if (msg.seq === win._chmodSeq) {
                if (msg.ok && win.propsOpen && win.propsData) {
                    win._loadProps(win.propsData.path)
                } else if (!msg.ok && msg.error) {
                    win.statusError = msg.error
                    errTimer.restart()
                }
            } else if (msg.seq === win._openWithRunSeq) {
                if (!msg.ok && msg.error) {
                    win.statusError = msg.error
                    errTimer.restart()
                }
            }
        }
    }

    onCurrentJobChanged: {
        if (currentJob === null) transferOpen = false       // the band shows a job; its card opens by a press on the band
    }

    Timer {
        id: errTimer
        interval: 5000
        onTriggered: win.statusError = ""
    }

    Component.onCompleted: {
        FileManagerHost.loadPlaces()
        const kept = winSpec && winSpec.resume && Config.get("file_picker.restore_tabs", true) !== false ? FileMemory.get("tabs", null) : null
        if (kept && kept.dirs && kept.dirs.length > 1) {
            for (const d of kept.dirs) addTab(d, "")
            activeTab = Math.max(0, Math.min(tabs.length - 1, kept.active || 0))
        } else addTab(winSpec ? winSpec.startDir : "", winSpec ? winSpec.selectPath : "")
    }

    onClosed: {
        FileMemory.set("tabs", { dirs: tabs.map(t => t.dir), active: activeTab })
        const oldTabs = tabs
        const oldSplit = splitModel
        splitOpen = false
        splitModel = null
        tabs = []
        for (let i = 0; i < oldTabs.length; i++) {
            oldTabs[i].cleanup()
            oldTabs[i].destroy(1000)
        }
        if (oldSplit) {
            oldSplit.cleanup()
            oldSplit.destroy(1000)
        }
        if (winSpec) FileManagerHost.closeWindow(winSpec.id)
    }

    // Focus helper: ensures the active browser pane (`Main.qml`) owns keyboard focus for all shortcuts
    function focusActivePane() {
        if (propsOpen || openWithOpen || pendingDeletePaths.length > 0 || pendingEmptyTrash || conflict !== null || locked !== null) return
        const target = (splitOpen && activePane === 1 && look2.obj) ? look2.obj : look.obj
        if (target && target.forceActiveFocus) target.forceActiveFocus()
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

    onActiveTabChanged: Qt.callLater(focusActivePane)
    onActivePaneChanged: Qt.callLater(focusActivePane)
    onPropsOpenChanged: {
        if (propsOpen) return
        _stopProps()
        Qt.callLater(focusActivePane)
    }
    onOpenWithOpenChanged: if (!openWithOpen) Qt.callLater(focusActivePane)

    // Load the exact same browser package as FileWindow (zero UI duplication)
    PackageHost {
        id: look
        slot: "file-picker"
        fallback: win.builtin + "file-pickers/kvarts/Main.qml"
        url: win.primaryModel ? (Config.get("pkg.file-picker", "") || fallback) : ""
        into: pkgHolder
        props: ({ picker: win.primaryModel })
        check: o => !(o instanceof Item) ? "its root is not an Item" : ""
        onObjChanged: if (obj) Qt.callLater(win.focusActivePane)
    }
    Binding { target: look.obj; when: look.obj !== null; property: "width"; value: pkgHolder.width }
    Binding { target: look.obj; when: look.obj !== null; property: "height"; value: pkgHolder.height }
    Binding {
        target: look.obj
        when: look.obj !== null && win.shownPrimary !== null
        property: "picker"
        value: win.shownPrimary
        restoreMode: Binding.RestoreNone
    }

    // Optional second pane for Split View (F3)
    PackageHost {
        id: look2
        slot: "file-picker"
        fallback: win.builtin + "file-pickers/kvarts/Main.qml"
        url: (win.splitOpen && win.splitModel) ? (Config.get("pkg.file-picker", "") || fallback) : ""
        into: pkgHolder2
        props: ({ picker: win.splitModel })
        check: o => !(o instanceof Item) ? "its root is not an Item" : ""
    }
    Binding { target: look2.obj; when: look2.obj !== null; property: "width"; value: pkgHolder2.width }
    Binding { target: look2.obj; when: look2.obj !== null; property: "height"; value: pkgHolder2.height }
    Binding {
        target: look2.obj
        when: look2.obj !== null && win.shownSplit !== null
        property: "picker"
        value: win.shownSplit
        restoreMode: Binding.RestoreNone
    }

    component Service: Text {
        color: Theme.dim
        font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }
    function showTransfer(on) {
        transferOpen = on
    }

    // one row of a dialog: a small capital label and its value (numbers and paths in the mono face)
    component PropRow: Item {
        property string label: ""
        property string value: ""
        property bool mono: false
        visible: value !== ""
        width: parent ? parent.width : 0
        height: visible ? Math.max(20, valueText.implicitHeight + 2) : 0
        Text {
            width: 92; y: 2; elide: Text.ElideRight
            text: parent.label; color: Theme.dim
            font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
        }
        Text {
            id: valueText
            x: 100; width: parent.width - 100; wrapMode: Text.WrapAnywhere
            text: parent.value; color: Theme.ink
            font.family: parent.mono ? Theme.fontMono : Theme.fontUi; font.pixelSize: parent.mono ? Theme.fLabel : Theme.fBody
        }
    }

    Surface {
        material: "window"
        id: frame
        anchors.fill: parent
        focus: true

        Keys.onPressed: event => {
            const ctrl = (event.modifiers & Qt.ControlModifier) !== 0
            const k = win.latinKey(event)
            if (event.key === Qt.Key_F3) {
                win.toggleSplit()
                event.accepted = true
                return
            }
            if (ctrl && k === Qt.Key_T && (event.modifiers & Qt.ShiftModifier)) {
                win.reopenTab()
                event.accepted = true
                return
            }
            if (ctrl && k === Qt.Key_T) {
                win.addTab(win.activeModel ? win.activeModel.dir : "", "")
                event.accepted = true
                return
            }
            if (ctrl && k === Qt.Key_W) {
                win.closeTab(win.activeTab)
                event.accepted = true
                return
            }
            if (ctrl && k === Qt.Key_N && !(event.modifiers & (Qt.ShiftModifier | Qt.AltModifier))) {
                FileManagerHost.openWindow(win.activeModel ? win.activeModel.dir : "", "")
                event.accepted = true
                return
            }
            if (ctrl && (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) && win.tabs.length > 1) {
                const shift = (event.modifiers & Qt.ShiftModifier) !== 0 || event.key === Qt.Key_Backtab
                win.activeTab = (win.activeTab + (shift ? -1 : 1) + win.tabs.length) % win.tabs.length
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Escape) {
                if (win.propsOpen) { win.propsOpen = false; event.accepted = true; return }
                if (win.openWithOpen) { win.openWithOpen = false; event.accepted = true; return }
                if (win.pendingDeletePaths.length > 0 || win.pendingEmptyTrash) {
                    win.pendingDeletePaths = []
                    win.pendingEmptyTrash = false
                    event.accepted = true
                }
            }
        }

        // Tabs, there as soon as there are two of them: with one its name would only say again what the path says
        Item {
            id: tabBar
            anchors { top: parent.top; left: parent.left; right: parent.right }
            visible: win.tabs.length > 1
            height: visible ? Theme.ctlH + 12 : 0

            Row {
                height: Theme.ctlH
                anchors { left: parent.left; leftMargin: 8; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                spacing: 6

                Repeater {
                    model: win.tabs
                    delegate: TextButton {
                        id: tab
                        required property var modelData
                        required property int index
                        readonly property bool active: index === win.activeTab
                        readonly property string tabDir: modelData ? modelData.dir : ""
                        readonly property bool under: {
                            if (!win.carrying) return false
                            const p = tab.mapToItem(null, 0, 0)
                            const dx = FileManagerHost.dragWinX
                            const dy = FileManagerHost.dragWinY
                            return dx >= p.x && dx <= p.x + tab.width && dy >= p.y && dy <= p.y + tab.height
                        }
                        // a drop on the tab itself goes into its folder, if something can be put there
                        readonly property bool dragOver: under && tabDir !== "" && tabDir !== FileManagerHost.dragSourceDir
                            && !!modelData && !modelData.protectedDir && !modelData.isTrash
                        onDragOverChanged: {
                            if (dragOver) {
                                FileManagerHost.setDragTarget({ kind: "dir", path: tabDir, label: win.tabTitle(tabDir) })
                            } else if (FileManagerHost.dragTarget && FileManagerHost.dragTarget.path === tabDir) {
                                FileManagerHost.setDragTarget(null)
                            }
                        }
                        asWritten: true
                        // the tab one is in is raised: white is kept for what is switched on
                        color: active || tabHover.hovered ? Theme.raised : Theme.button
                        border.color: active ? Theme.faint : Theme.line
                        text: win.tabTitle(tabDir); tip: tabDir
                        width: Math.min(200, implicitWidth + 32)
                        onClicked: {
                            if (win.primaryModel) win.primaryModel.cancelInlineRename()
                            win.activeTab = index
                        }

                        HoverHandler { id: tabHover }
                        // a file held over the tab opens it, to be put deeper inside
                        DragHover {
                            anchors.fill: parent
                            held: tab.under
                            armed: !tab.active
                            onTriggered: {
                                if (win.primaryModel) win.primaryModel.cancelInlineRename()
                                win.activeTab = tab.index
                            }
                        }
                        // a file dragged over the tab: it goes into that tab's folder
                        Surface {
                            anchors.fill: parent; radius: Theme.rCtl; color: "transparent"
                            border.width: 2; border.color: Theme.accent
                            visible: tab.dragOver
                        }
                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.MiddleButton
                            onClicked: win.closeTab(tab.index)
                        }
                        GlyphButton {
                            visible: tab.active || tabHover.hovered
                            x: parent.width - width - 2; anchors.verticalCenter: parent.verticalCenter
                            width: 24; height: 24
                            quiet: true; icon: "window-close"; tip: I18n.tr("Close the tab"); shortcut: tab.active ? "Ctrl+W" : ""
                            activeFocusOnTab: false
                            onClicked: win.closeTab(tab.index)
                        }
                    }
                }
                GlyphButton { quiet: true; icon: "tab-new"; tip: I18n.tr("New tab"); shortcut: "Ctrl+T"; onClicked: win.addTab(win.activeModel ? win.activeModel.dir : "", "") }
            }

            Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Theme.line }
        }

        // Shared browser interior (single pane or side-by-side Split View)
        Item {
            id: panesArea
            anchors { top: tabBar.bottom; left: parent.left; right: parent.right; bottom: jobBand.top }

            Item {
                id: pkgHolder
                anchors { top: parent.top; bottom: parent.bottom; left: parent.left }
                width: !win.splitOpen ? parent.width
                     : (win.splitLeftW < 0 ? Math.floor((parent.width - win.sideWidth - 1) / 2) + win.sideWidth : Math.max(win.sideWidth + 260, Math.min(parent.width - 321, win.splitLeftW)))
                clip: true

                MouseArea {
                    anchors.fill: parent
                    z: 100
                    propagateComposedEvents: true
                    acceptedButtons: Qt.AllButtons
                    onPressed: mouse => {
                        // the places belong to both: a press there does not take the keys from the other folder
                        if (mouse.x >= win.sideWidth) win.activePane = 0
                        else if (win.activePane === 1) { mouse.accepted = false; return }
                        if (look.obj && !look.obj.activeFocus) look.obj.forceActiveFocus()
                        mouse.accepted = false
                    }
                }
            }

            Rectangle {
                visible: win.splitOpen
                anchors { top: parent.top; bottom: parent.bottom; left: pkgHolder.right }
                width: 1
                color: Theme.line
            }

            DragHandle {
                visible: win.splitOpen
                anchors { top: parent.top; bottom: parent.bottom; horizontalCenter: pkgHolder.right }
                line: true
                value: pkgHolder.width
                min: win.sideWidth + 260; max: Math.max(min, panesArea.width - 321)
                onResized: v => win.splitLeftW = v
            }

            Item {
                id: pkgHolder2
                opacity: win.activePane === 1 ? 1 : 0.82
                visible: win.splitOpen
                anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
                width: win.splitOpen ? (parent.width - pkgHolder.width - 1) : 0
                clip: true

                MouseArea {
                    anchors.fill: parent
                    z: 100
                    propagateComposedEvents: true
                    acceptedButtons: Qt.AllButtons
                    onPressed: mouse => {
                        win.activePane = 1
                        if (look2.obj && !look2.obj.activeFocus) look2.obj.forceActiveFocus()
                        mouse.accepted = false
                    }
                }
            }

            // The pane that takes the keys in Split View: a light line over its header
            Rectangle {
                visible: win.splitOpen
                z: 101
                height: 2
                color: Theme.accent
                x: win.activePane === 1 ? (pkgHolder.width + 1) : win.sideWidth
                width: win.activePane === 1 ? pkgHolder2.width : pkgHolder.width - win.sideWidth
                anchors.top: parent.top
            }

            // The folder a pane shows, as a place to drop into: the other pane in Split View, or a tab opened on the way
            Item {
                id: paneDrop
                visible: win.carrying
                readonly property bool overLeft: {
                    if (!visible || !win.primaryModel || win.primaryModel.dir === FileManagerHost.dragSourceDir || win.primaryModel.protectedDir || win.primaryModel.isTrash || win.primaryModel.archive !== "") return false
                    const p = pkgHolder.mapToItem(null, 0, 0)
                    const dx = FileManagerHost.dragWinX, dy = FileManagerHost.dragWinY
                    return dx >= p.x + win.sideWidth && dx <= p.x + pkgHolder.width && dy >= p.y + win.stripHeight && dy <= p.y + pkgHolder.height
                }
                readonly property bool overRight: {
                    if (!visible || !win.splitOpen || !win.splitModel || win.splitModel.dir === FileManagerHost.dragSourceDir || win.splitModel.protectedDir || win.splitModel.isTrash) return false
                    const p = pkgHolder2.mapToItem(null, 0, 0)
                    const dx = FileManagerHost.dragWinX, dy = FileManagerHost.dragWinY
                    return dx >= p.x && dx <= p.x + pkgHolder2.width && dy >= p.y + win.stripHeight && dy <= p.y + pkgHolder2.height
                }
                function claim(model) { FileManagerHost.setDragTarget({ kind: "dir", path: model.dir, label: win.tabTitle(model.dir) }) }
                function drop(model) { if (model && FileManagerHost.dragTarget && FileManagerHost.dragTarget.path === model.dir) FileManagerHost.setDragTarget(null) }
                onOverLeftChanged: if (overLeft) claim(win.primaryModel); else drop(win.primaryModel)
                onOverRightChanged: if (overRight) claim(win.splitModel); else drop(win.splitModel)
                // a folder under the pointer takes the target for itself; off it, the pane has it again
                Connections {
                    target: FileManagerHost
                    function onDragTargetChanged() {
                        if (FileManagerHost.dragTarget !== null || !FileManagerHost.dragActive) return
                        if (paneDrop.overLeft) paneDrop.claim(win.primaryModel)
                        else if (paneDrop.overRight) paneDrop.claim(win.splitModel)
                    }
                }
            }
        }

        // The running job: what it does, how far it is, the details, pause and stop. A press anywhere on it opens the details too.
        Rectangle {
            id: jobBand
            readonly property var j: win.currentJob
            readonly property bool paused: j !== null && j.state === "paused"
            visible: j !== null
            anchors { left: parent.left; right: parent.right; bottom: serviceLine.top }
            height: visible ? 48 : 0
            color: jobMa.containsMouse ? Theme.button : Theme.paper
            Glide { on: jobMa.containsMouse }
            Rectangle { width: parent.width; height: 1; color: Theme.line }
            MouseArea { id: jobMa; anchors.fill: parent; hoverEnabled: true; onClicked: win.showTransfer(!win.transferOpen) }
            Text {
                id: jobText
                anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                width: Math.min(implicitWidth, parent.width * 0.42)
                elide: Text.ElideMiddle
                text: {
                    const j = jobBand.j
                    if (!j) return ""
                    const verb = j.op === "move" ? I18n.tr("Moving") : j.op === "extract" ? I18n.tr("Extracting")
                        : j.op === "compress" ? I18n.tr("Compressing") : j.op === "convert" ? I18n.tr("Converting") : I18n.tr("Copying")
                    return verb + (j.title ? " “" + j.title + "”" : "") + (j.current ? ": " + j.current : "")
                }
                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            ProgressBar {
                id: track
                anchors { left: jobText.right; leftMargin: 16; right: jobPart.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                paused: jobBand.paused
                indeterminate: jobBand.j !== null && jobBand.j.total_bytes === 0 && jobBand.j.total_files <= 1
                value: {
                    const j = jobBand.j
                    if (!j) return 0
                    if (j.total_bytes > 0) return Math.min(1, j.done_bytes / j.total_bytes)
                    return j.total_files > 0 ? Math.min(1, j.done_files / j.total_files) : 0
                }
            }
            Text {
                id: jobPart
                anchors { right: jobActs.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                width: 40; horizontalAlignment: Text.AlignRight
                text: Math.round(track.value * 100) + " %"
                color: jobBand.paused ? Theme.gold : Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fNote
            }
            Row {
                id: jobActs
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                spacing: 2
                TextButton { asWritten: true; text: I18n.tr("Details") + (win.transferOpen ? "  ▾" : "  ▴"); Accessible.name: I18n.tr("Details"); chosen: win.transferOpen; onClicked: win.showTransfer(!win.transferOpen) }
                GlyphButton {
                    quiet: true; icon: jobBand.paused ? "media-playback-start" : "media-playback-pause"
                    tip: jobBand.paused ? I18n.tr("Go on") : I18n.tr("Pause")
                    onClicked: {
                        if (!jobBand.j) return
                        if (jobBand.paused) FileManagerHost.resumeJob(jobBand.j.job_id)
                        else FileManagerHost.pauseJob(jobBand.j.job_id)
                    }
                }
                GlyphButton { quiet: true; icon: "window-close"; tip: I18n.tr("Stop"); onClicked: if (jobBand.j) FileManagerHost.cancelJob(jobBand.j.job_id) }
            }
        }

        // The service line: what is chosen, what went wrong. How much there is in all stands over the files, how much is
        // free beside the disks.
        Rectangle {
            id: serviceLine
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 28
            color: Theme.sheet
            readonly property var m: win.activeModel
            readonly property int chosen: m ? (m.selectedPaths || []).length : 0
            Rectangle { width: parent.width; height: 1; color: Theme.line }
            Service {
                anchors { left: parent.left; leftMargin: 14; right: hint.left; rightMargin: 18; verticalCenter: parent.verticalCenter }
                elide: Text.ElideRight
                Accessible.role: win.statusError !== "" ? Accessible.AlertMessage : Accessible.StaticText
                Accessible.name: text
                color: win.statusError !== "" ? Theme.redBright : Theme.inkBright
                text: {
                    if (win.statusError !== "") return win.statusError
                    if (serviceLine.chosen === 0) return ""
                    const picked = {}
                    for (const p of serviceLine.m.selectedPaths) picked[p] = true
                    let bytes = 0
                    for (const e of serviceLine.m.entries) if (picked[e.path] && !e.is_dir) bytes += e.size
                    return I18n.trc("files", "Chosen: %1").arg(serviceLine.chosen) + (bytes > 0 ? " · " + win.formatBytes(bytes) : "")
                }
            }
            Service {
                id: hint
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                visible: win.width > 800
                text: serviceLine.chosen > 0 ? I18n.tr("Space: quick look") : I18n.tr("F1: keys")
            }
        }

        // What was just done, and the way back
        Notice {
            id: notice
            anchors { horizontalCenter: parent.horizontalCenter; bottom: jobBand.top; bottomMargin: 14 }
            onActed: { FileManagerHost.undo(); win.focusActivePane() }
        }

        // Floating transfer details popover with live SpeedGraph
        TransferPopover {
            z: 75
            anchors { right: parent.right; bottom: jobBand.top; rightMargin: 12; bottomMargin: 10 }
            jobs: win.activeJobList
            speedsMap: FileManagerHost.jobSpeeds
            open: win.transferOpen
            onCloseRequested: win.transferOpen = false
            onPauseRequested: jobId => FileManagerHost.pauseJob(jobId)
            onResumeRequested: jobId => FileManagerHost.resumeJob(jobId)
            onCancelRequested: jobId => FileManagerHost.cancelJob(jobId)
        }

        // ---- the questions -------------------------------------------------------------------------------------

        // Permanent delete / Empty Trash
        Modal {
            anchors.fill: parent
            z: 83
            open: win.pendingDeletePaths.length > 0 || win.pendingEmptyTrash
            title: win.pendingEmptyTrash ? I18n.tr("Empty the Trash?") : win.pendingDeletePaths.length === 1 ? I18n.tr("Delete this file permanently?") : I18n.trn("Delete {n} file permanently?", "Delete {n} files permanently?", win.pendingDeletePaths.length)
            onDismissed: { win.pendingDeletePaths = []; win.pendingEmptyTrash = false }

            Text {
                width: parent.width; wrapMode: Text.Wrap
                textFormat: Text.PlainText
                visible: !win.pendingEmptyTrash
                // which ones: the first names, and how many more
                text: win.pendingDeletePaths.slice(0, 5).map(p => p.slice(p.lastIndexOf("/") + 1)).join("\n")
                      + (win.pendingDeletePaths.length > 5 ? "\n" + I18n.tr("and %1 more").arg(win.pendingDeletePaths.length - 5) : "")
                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            Text {
                width: parent.width; wrapMode: Text.Wrap
                text: win.pendingEmptyTrash ? I18n.tr("Everything in it will be gone. This cannot be undone.") : I18n.tr("This cannot be undone.")
                color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            buttons: [
                TextButton {
                    text: I18n.tr("Cancel")
                    onClicked: { win.pendingDeletePaths = []; win.pendingEmptyTrash = false }
                },
                TextButton {
                    text: win.pendingEmptyTrash ? I18n.tr("Empty Trash") : I18n.tr("Delete permanently")
                    on: true
                    onClicked: {
                        if (win.pendingEmptyTrash) {
                            win.pendingEmptyTrash = false
                            if (win.activeModel) win.activeModel.emptyTrash()
                        } else {
                            const list = win.pendingDeletePaths.slice()
                            win.pendingDeletePaths = []
                            if (win.activeModel) win.activeModel.deletePermanent(list)
                        }
                    }
                }
            ]
        }

        // The archive that was opened or unpacked needs a password
        Modal {
            anchors.fill: parent
            z: 84
            open: win.locked !== null
            title: I18n.tr("Password of the archive")
            onDismissed: FileManagerHost.archivePassword("")

            Text {
                width: parent.width; wrapMode: Text.WrapAnywhere
                text: win.locked ? win.locked.path.slice(win.locked.path.lastIndexOf("/") + 1) : ""
                color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
            }
            Field {
                id: lockedField
                width: parent.width
                echoMode: TextInput.Password
                placeholder: I18n.tr("Password")
                onAccepted: if (text !== "") FileManagerHost.archivePassword(text)
            }
            Text {
                visible: win.locked !== null && win.locked.wrong === true
                width: parent.width; wrapMode: Text.Wrap
                text: I18n.tr("This password does not fit")
                color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
            }
            buttons: [
                TextButton { text: I18n.tr("Cancel"); onClicked: FileManagerHost.archivePassword("") },
                TextButton { text: I18n.tr("Open"); on: true; onClicked: if (lockedField.text !== "") FileManagerHost.archivePassword(lockedField.text) }
            ]
        }

        // The name is taken: what to do (the job waits for the answer)
        Modal {
            anchors.fill: parent
            z: 80
            open: win.conflict !== null
            title: win.conflict && win.conflict.dst_is_dir ? I18n.tr("Folder already exists") : I18n.tr("File already exists")
            cardWidth: 520
            onDismissed: if (win.conflict) FileManagerHost.resolveConflict(win.conflict.job_id, "cancel", false, "")

            Text {
                width: parent.width; wrapMode: Text.WrapAnywhere
                text: win.conflict ? win.conflict.dst : ""
                color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
            }
            Text {
                visible: win.conflictFolders || win.conflictMixed
                width: parent.width; wrapMode: Text.WordWrap
                text: win.conflictFolders
                    ? I18n.tr("The contents of both folders will be joined. You will be asked about files with the same name.")
                    : I18n.tr("A file and a folder cannot replace each other.")
                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            // Side-by-side comparison of source vs destination (Win11 style)
            Row {
                visible: win.conflict !== null && !win.conflictFolders && !win.conflictMixed
                width: parent.width
                spacing: 10
                Surface {
                    width: (parent.width - 10) / 2
                    height: srcCol.implicitHeight + 16
                    radius: Theme.rCtl
                    color: Theme.well
                    border.width: 1; border.color: Theme.line
                    Column {
                        id: srcCol
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 8 }
                        spacing: 2
                        Text { text: I18n.tr("Source"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                        Text { text: win.conflict ? win.formatBytes(win.conflict.src_size || 0) : ""; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                        Text { text: (win.conflict && win.conflict.src_mtime) ? Qt.formatDateTime(new Date(win.conflict.src_mtime * 1000), "yyyy-MM-dd HH:mm") : ""; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    }
                }
                Surface {
                    width: (parent.width - 10) / 2
                    height: dstCol.implicitHeight + 16
                    radius: Theme.rCtl
                    color: Theme.well
                    border.width: 1; border.color: Theme.line
                    Column {
                        id: dstCol
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 8 }
                        spacing: 2
                        Text { text: I18n.tr("Existing"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                        Text { text: win.conflict ? win.formatBytes(win.conflict.dst_size || 0) : ""; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                        Text { text: (win.conflict && win.conflict.dst_mtime) ? Qt.formatDateTime(new Date(win.conflict.dst_mtime * 1000), "yyyy-MM-dd HH:mm") : ""; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    }
                }
            }
            Row {
                spacing: 8
                Toggle { anchors.verticalCenter: parent.verticalCenter; checked: win.conflictApplyAll; onToggled: on => win.conflictApplyAll = on }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: I18n.tr("Apply to all conflicts")
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
            }
            buttons: [
                TextButton {
                    text: I18n.tr("Cancel")
                    onClicked: if (win.conflict) FileManagerHost.resolveConflict(win.conflict.job_id, "cancel", false, "")
                },
                TextButton {
                    text: I18n.tr("Skip")
                    onClicked: if (win.conflict) FileManagerHost.resolveConflict(win.conflict.job_id, "skip", win.conflictApplyAll, "")
                },
                TextButton {
                    text: I18n.tr("Keep both")
                    onClicked: if (win.conflict) FileManagerHost.resolveConflict(win.conflict.job_id, "rename", win.conflictApplyAll, "")
                },
                TextButton {
                    visible: !win.conflictMixed
                    text: win.conflictFolders ? I18n.tr("Join") : I18n.tr("Overwrite")
                    on: true
                    onClicked: if (win.conflict) FileManagerHost.resolveConflict(win.conflict.job_id, "overwrite", win.conflictApplyAll, "")
                }
            ]
        }

        // Properties (Alt+Enter, context menu) — modern tabbed dialog
        Modal {
            id: propsModal
            anchors.fill: parent
            z: 81
            open: win.propsOpen
            title: I18n.tr("Properties")
            cardWidth: 500
            onDismissed: win.propsOpen = false

            function modeString(m) {
                const bits = [0o400, 0o200, 0o100, 0o040, 0o020, 0o010, 0o004, 0o002, 0o001]
                const chars = ["r", "w", "x", "r", "w", "x", "r", "w", "x"]
                let out = ""
                for (let i = 0; i < 9; i++) out += (m & bits[i]) ? chars[i] : "-"
                return out
            }

            function toggleBit(bit, on) {
                if (!win.propsData) return
                const next = on ? (win.propsData.mode | bit) : (win.propsData.mode & ~bit)
                win._chmodSeq = FileManagerHost.chmod(win.propsData.path, next)
            }

            Text {
                visible: win.propsLoading && !win.propsData
                text: I18n.tr("Calculating…")
                color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }

            // Header summary card with icon, filename, type/size subtitle, and quick copy-path button
            Surface {
                visible: win.propsData !== null
                width: parent.width
                height: 60
                radius: Theme.rCtl
                color: Theme.well
                border.width: 1; border.color: Theme.line

                Surface {
                    id: pIcoBox
                    anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                    width: 38; height: 38
                    radius: Theme.rCtl
                    color: Theme.sheet
                    border.width: 1; border.color: Theme.line

                    Icon {
                        anchors.centerIn: parent
                        size: 20
                        name: win.propsData && win.propsData.is_dir ? "folder" : (win.propsData && win.propsData.is_symlink ? "insert-link" : "document-properties")
                        color: Theme.inkBright
                    }
                }

                Column {
                    anchors { left: pIcoBox.right; leftMargin: 12; right: copyPathBtn.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    spacing: 2
                    Text {
                        width: parent.width; elide: Text.ElideMiddle
                        text: win.propsData ? win.propsData.name : ""
                        color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold
                    }
                    Text {
                        width: parent.width; elide: Text.ElideRight
                        text: {
                            const p = win.propsData
                            if (!p) return ""
                            const sz = p.is_dir
                                ? win.folderSizeText(p)
                                : win.formatBytes(p.size)
                            return p.mime + "  ·  " + sz
                        }
                        color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                    }
                }

                GlyphButton {
                    id: copyPathBtn
                    anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    quiet: true; icon: "edit-copy-path"; tip: I18n.tr("Copy path")
                    onClicked: if (win.propsData) FileManagerHost.copyText(win.propsData.path)
                }
            }

            // Segmented tab bar: General | Permissions | Checksums
            Surface {
                visible: win.propsData !== null
                width: parent.width
                height: 32
                radius: Theme.radius * Style.tabs.radius
                color: Style.tabs.fill
                border.width: Theme.border; border.color: Style.tabs.line

                Row {
                    anchors { fill: parent; margins: 3 }
                    spacing: 3
                    readonly property int tabCount: win.propsIsFile ? 3 : 2
                    readonly property real tabW: (width - (tabCount - 1) * 3) / tabCount

                    Repeater {
                        model: win.propsIsFile
                               ? [
                                   { id: "general", label: I18n.tr("General") },
                                   { id: "permissions", label: I18n.tr("Permissions") },
                                   { id: "checksums", label: I18n.tr("Checksums") }
                                 ]
                               : [
                                   { id: "general", label: I18n.tr("General") },
                                   { id: "permissions", label: I18n.tr("Permissions") }
                                 ]
                        delegate: Surface {
                            required property var modelData
                            readonly property bool active: win.propsTab === modelData.id
                            width: parent.tabW
                            height: parent.height
                            radius: Theme.radius * Style.tabs.plate_radius; border.width: 0
                            color: active ? Style.tabs.on.plate : (tMa.containsMouse ? Style.tabs.hover.plate : Style.tabs.plate)
                            Glide { on: tMa.containsMouse }
                            Text {
                                anchors.centerIn: parent
                                text: modelData.label
                                color: active ? Style.tabs.on.text : Theme.ink
                                font.family: Theme.fontUi
                                font.pixelSize: Theme.fLabel
                                font.weight: active ? Font.Bold : Font.Normal
                            }
                            MouseArea {
                                id: tMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: win.propsTab = modelData.id
                            }
                        }
                    }
                }
            }

            // Tab 1: General
            Column {
                visible: win.propsData !== null && win.propsTab === "general"
                width: parent.width
                spacing: 8

                PropRow { label: I18n.tr("Path"); mono: true; value: win.propsData ? win.propsData.path : "" }
                PropRow { label: I18n.tr("Type"); mono: true; value: win.propsData ? win.propsData.mime : "" }
                PropRow {
                    label: I18n.tr("Size"); mono: true
                    value: {
                        const p = win.propsData
                        if (!p) return ""
                        if (p.is_dir) return win.folderSizeText(p)
                        return win.formatBytes(p.size) + "  (" + p.size + " B)"
                    }
                }
                PropRow { label: I18n.tr("Modified"); mono: true; value: win.propsData && win.propsData.mtime ? Qt.formatDateTime(new Date(win.propsData.mtime * 1000), "yyyy-MM-dd HH:mm:ss") : "" }
                PropRow {
                    label: I18n.tr("Owner"); mono: true
                    value: win.propsData ? (win.propsData.owner + ":" + win.propsData.group) : ""
                }
                PropRow { label: I18n.tr("Target"); mono: true; value: win.propsData && win.propsData.is_symlink ? win.propsData.symlink_target : "" }
            }

            // Tab 2: Permissions (Owner / Group / Others matrix + octal readout)
            Column {
                visible: win.propsData !== null && win.propsTab === "permissions"
                width: parent.width
                spacing: 10

                Surface {
                    width: parent.width
                    height: 34
                    radius: Theme.rCtl
                    color: Theme.well
                    border.width: 1; border.color: Theme.line

                    Text {
                        anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                        text: win.propsData ? (win.propsData.owner + ":" + win.propsData.group) : ""
                        color: Theme.ink
                        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                    }
                    Text {
                        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                        text: win.propsData ? (propsModal.modeString(win.propsData.mode) + "   " + ("0" + (win.propsData.mode & 0o777).toString(8)).slice(-4)) : ""
                        color: Theme.inkBright
                        font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.Bold
                    }
                }

                Item {
                    width: parent.width; height: 18
                    Text { x: 0; text: I18n.tr("Scope"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                    Text { x: 150; text: I18n.tr("Read"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                    Text { x: 255; text: I18n.tr("Write"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                    Text { x: 360; text: I18n.tr("Execute"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold }
                }

                Repeater {
                    model: [
                        { label: I18n.tr("Owner"), r: 0o400, w: 0o200, x: 0o100 },
                        { label: I18n.tr("Group"), r: 0o040, w: 0o020, x: 0o010 },
                        { label: I18n.tr("Others"), r: 0o004, w: 0o002, x: 0o001 }
                    ]
                    delegate: Item {
                        required property var modelData
                        width: parent.width; height: 28
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: Theme.inkBright
                            font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                        }
                        Toggle {
                            x: 150; anchors.verticalCenter: parent.verticalCenter
                            checked: win.propsData ? ((win.propsData.mode & modelData.r) !== 0) : false
                            onToggled: on => propsModal.toggleBit(modelData.r, on)
                        }
                        Toggle {
                            x: 255; anchors.verticalCenter: parent.verticalCenter
                            checked: win.propsData ? ((win.propsData.mode & modelData.w) !== 0) : false
                            onToggled: on => propsModal.toggleBit(modelData.w, on)
                        }
                        Toggle {
                            x: 360; anchors.verticalCenter: parent.verticalCenter
                            checked: win.propsData ? ((win.propsData.mode & modelData.x) !== 0) : false
                            onToggled: on => propsModal.toggleBit(modelData.x, on)
                        }
                    }
                }
            }

            // Tab 3: Checksums (files only — auto-calculated on tab open, click hash to copy)
            Column {
                visible: win.propsData !== null && !win.propsData.is_dir && win.propsTab === "checksums"
                width: parent.width
                spacing: 10

                Text {
                    visible: win.hashLoading && win.hashSha256 === ""
                    text: I18n.tr("Calculating…")
                    color: Theme.dim
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fBody
                }

                Repeater {
                    model: [
                        { id: "sha256", label: "SHA-256", val: win.hashSha256 },
                        { id: "md5", label: "MD5", val: win.hashMd5 }
                    ]
                    delegate: Surface {
                        required property var modelData
                        visible: modelData.val !== ""
                        width: parent.width
                        height: hCol.implicitHeight + 16
                        radius: Theme.rCtl
                        color: hMa.containsMouse ? Theme.raised : Theme.well
                        Glide { on: hMa.containsMouse }
                        border.width: 1
                        border.color: win.hashCopied === modelData.id ? Theme.accent : (hMa.containsMouse ? Theme.ink : Theme.line)

                        Column {
                            id: hCol
                            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 10 }
                            spacing: 4

                            Item {
                                width: parent.width; height: 16
                                Text {
                                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                                    text: modelData.label
                                    color: Theme.dim
                                    font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: Font.Bold; font.letterSpacing: Theme.track
                                }
                                Text {
                                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                    text: win.hashCopied === modelData.id ? I18n.tr("Copied") : (hMa.containsMouse ? I18n.tr("Click to copy") : "")
                                    color: win.hashCopied === modelData.id ? Theme.accent : Theme.faint
                                    font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                                }
                            }

                            Text {
                                width: parent.width
                                wrapMode: Text.WrapAnywhere
                                text: modelData.val
                                color: Theme.inkBright
                                font.family: Theme.fontMono
                                font.pixelSize: Theme.fLabel
                            }
                        }

                        MouseArea {
                            id: hMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                FileManagerHost.copyText(modelData.val)
                                win.hashCopied = modelData.id
                                hashCopyTimer.restart()
                            }
                        }
                    }
                }
            }

            buttons: [
                TextButton { text: I18n.tr("Close"); on: true; onClicked: win.propsOpen = false }
            ]
        }

        // Open with…
        Modal {
            anchors.fill: parent
            z: 82
            open: win.openWithOpen
            title: I18n.tr("Open with…")
            cardWidth: 420
            onDismissed: win.openWithOpen = false

            Text {
                visible: win.openWithMime !== ""
                width: parent.width; elide: Text.ElideRight
                text: win.openWithMime
                color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
            }
            Field {
                id: owSearch
                width: parent.width
                placeholder: I18n.tr("Search applications…")
                onTextChanged: win.openWithQuery = text
                onAccepted: {
                    const list = win.openWithVisibleList || []
                    if (list.length > 0) {
                        win._openWithRunSeq = FileManagerHost.openWith(win.openWithPath, list[0].desktop_id, win.openWithSetDefault)
                        win.openWithOpen = false
                    }
                }
            }
            Text {
                visible: win.openWithLoading
                text: I18n.tr("Loading…")
                color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            ListView {
                id: owList
                width: parent.width
                height: Math.min(280, Math.max(0, count * Theme.itemH))
                visible: !win.openWithLoading && count > 0
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: win.openWithVisibleList
                delegate: MenuRow {
                    id: appRow
                    required property var modelData
                    width: ListView.view.width
                    text: modelData.name || modelData.desktop_id
                    trail: modelData.is_default === true ? I18n.tr("Default") : ""
                    onClicked: {
                        win._openWithRunSeq = FileManagerHost.openWith(win.openWithPath, modelData.desktop_id, win.openWithSetDefault)
                        win.openWithOpen = false
                    }
                    Image {
                        width: 18; height: 18; sourceSize: Qt.size(36, 36); asynchronous: Icons.apart(source)
                        readonly property string icoName: appRow.modelData.icon || "application-x-executable"
                        readonly property string viaTheme: Icons.path(icoName)
                        source: viaTheme ? FilePick.url(viaTheme) : Quickshell.iconPath(icoName, true)
                    }
                }
            }
            Text {
                visible: !win.openWithLoading && (win.openWithVisibleList || []).length === 0
                text: I18n.tr("No matching applications found")
                color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            TextButton {
                visible: !win.openWithLoading && win.openWithQuery.trim() === "" &&
                         win.openWithRecommended.length > 0 &&
                         (win.openWithList || []).length > win.openWithRecommended.length
                text: win.openWithShowAll ? I18n.tr("Show recommended only") : I18n.tr("Show all applications")
                onClicked: win.openWithShowAll = !win.openWithShowAll
            }
            Row {
                spacing: 8
                Toggle { anchors.verticalCenter: parent.verticalCenter; checked: win.openWithSetDefault; onToggled: on => win.openWithSetDefault = on }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: I18n.tr("Set as default for this type")
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
            }
            buttons: [ TextButton { text: I18n.tr("Cancel"); onClicked: win.openWithOpen = false } ]
        }

        // What is being dragged: follows the pointer over tabs, panes and the sidebar, and says where it would land
        DragCard {
            visible: win.carrying && FileManagerHost.dragWinX >= 0
            z: 200
            x: Math.max(8, Math.min(frame.width - width - 8, FileManagerHost.dragWinX + 16))
            y: Math.max(8, Math.min(frame.height - height - 8, FileManagerHost.dragWinY + 16))
            items: FileManagerHost.dragItems || []
            count: (FileManagerHost.dragSources || []).length
            copy: FileManagerHost.dragCopy
            target: FileManagerHost.dragTarget
        }
    }
}
