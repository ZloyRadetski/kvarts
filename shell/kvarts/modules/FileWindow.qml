import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Trusted platform frame for the `file-picker` slot.
// Owns the window chrome, resize grips, filter/choices/save controls, overwrite confirmation,
// and Cancel / Accept actions. The replaceable package (`packages/file-pickers/<id>/Main.qml`)
// draws the browser interior and interacts solely through the `picker` model object.
FloatingWindow {
    id: win
    property string builtin
    property var request
    property bool done: false

    title: "kvarts-filepicker"
    color: "transparent"
    implicitWidth: 920
    implicitHeight: 600
    minimumSize: Qt.size(640, 420)

    // Save-mode state owned exclusively by the trusted frame
    property string overwritePath: ""
    property string statusError: ""
    property int statSeq: 0
    property var choiceValues: ({})
    property bool filterMenuOpen: false

    Component.onCompleted: {
        const initChoices = {}
        const list = request.choices || []
        for (let i = 0; i < list.length; i++) initChoices[list[i].id] = list[i].selected || ""
        choiceValues = initChoices
        if (request.mode === "save" && request.current_name) {
            saveField.text = request.current_name
        }
        FilePickerHost.loadPlaces()
        model.navigate(request.start_dir || "", false)
    }

    onClosed: finish("cancel", [])

    function finish(state, paths) {
        if (done) return
        done = true
        FilePickerHost.answer(
            request.id,
            state === "accept" ? paths : [],
            state,
            model.currentFilter,
            choiceValues
        )
    }

    function activeFilterObj() {
        const fs = request.filters || []
        for (let i = 0; i < fs.length; i++) {
            if (fs[i].id === model.currentFilter) return fs[i]
        }
        return fs.length > 0 ? fs[0] : null
    }

    function canAccept() {
        if (request.mode === "folder") return model.dir !== ""
        if (request.mode === "save") return saveField.text.trim() !== "" && model.dir !== ""
        return model.selectedPaths.length > 0
    }

    function maybeAppendExtension(name) {
        if (name.indexOf(".") > 0) return name
        const f = activeFilterObj()
        if (!f || !f.patterns || f.patterns.length !== 1) return name
        const p = String(f.patterns[0])
        if (p.startsWith("*.") && p.indexOf("*", 1) < 0 && p.indexOf("?") < 0) {
            return name + p.slice(1)
        }
        return name
    }

    function confirm() {
        statusError = ""
        overwritePath = ""
        if (request.mode === "folder") {
            const dirs = model.selectedPaths.filter(p => model.isDirPath(p))
            if (dirs.length > 0) {
                finish("accept", request.multiple ? dirs : [dirs[0]])
            } else if (model.dir !== "") {
                finish("accept", [model.dir])
            }
            return
        }
        if (request.mode === "open") {
            const files = model.selectedPaths.filter(p => !model.isDirPath(p))
            if (files.length === 0) {
                if (model.selectedPaths.length === 1 && model.isDirPath(model.selectedPaths[0])) {
                    model.navigate(model.selectedPaths[0], true)
                }
                return
            }
            finish("accept", request.multiple ? files : [files[0]])
            return
        }
        // Save mode
        let raw = saveField.text.trim()
        if (raw === "") return
        if (raw.indexOf("/") >= 0 || raw === "." || raw === "..") {
            statusError = I18n.tr("File name cannot contain slashes")
            return
        }
        raw = maybeAppendExtension(raw)
        saveField.text = raw
        const base = model.dir === "/" ? "" : model.dir
        const target = base + "/" + raw
        statSeq = FilePickerHost.stat(target)
    }

    function confirmOverwrite() {
        if (overwritePath !== "") {
            const target = overwritePath
            overwritePath = ""
            finish("accept", [target])
        }
    }

    FileBrowserModel {
        id: model
        host: FilePickerHost
        isManager: false
        mode: win.request.mode || "open"
        preset: win.request.preset || "file"
        multiple: win.request.multiple === true && mode !== "save"
        filters: win.request.filters || []
        currentFilter: win.request.current_filter || ""
        activeFilterFn: function() { return win.activeFilterObj() }
        dir: win.request.start_dir || ""

        onNavigated: {
            win.overwritePath = ""
            win.statusError = ""
        }
        onSelectionChanged: f => {
            win.overwritePath = ""
            win.statusError = ""
            if (mode === "save" && f && !isDirPath(f)) {
                const idx = f.lastIndexOf("/")
                saveField.text = idx >= 0 ? f.slice(idx + 1) : f
            }
        }
        onFileActivated: entry => {
            if (mode === "save") {
                saveField.text = entry.name
                win.confirm()
            } else if (mode === "open") {
                select([entry.path], entry.path)
                win.confirm()
            }
        }
    }

    Connections {
        target: FilePickerHost
        function onStatResult(msg) {
            if (msg.seq !== win.statSeq) return
            if (msg.is_dir) {
                saveField.text = ""
                model.navigate(msg.path, true)
                return
            }
            if (!msg.writable_parent) {
                win.statusError = I18n.tr("Cannot write to this folder")
                return
            }
            if (msg.exists) {
                win.overwritePath = msg.path
                return
            }
            win.finish("accept", [msg.path])
        }
    }

    // Load the replaceable package inside the trusted frame; fallback to built-in kvarts package
    PackageHost {
        id: look
        slot: "file-picker"
        fallback: win.builtin + "file-pickers/kvarts/Main.qml"
        url: Config.get("pkg.file-picker", "") || fallback
        into: pkgHolder
        props: ({ picker: model })
        check: o => !(o instanceof Item) ? "its root is not an Item" : ""
    }
    Binding { target: look.obj; when: look.obj !== null; property: "width"; value: pkgHolder.width }
    Binding { target: look.obj; when: look.obj !== null; property: "height"; value: pkgHolder.height }

    Surface {
        material: "window"
        id: card
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: {
            if (win.filterMenuOpen) { win.filterMenuOpen = false; return }
            if (win.overwritePath !== "") { win.overwritePath = ""; return }
            win.finish("cancel", [])
        }

        // Edge & corner resize grips handled by KWin
        component Grip: MouseArea {
            property int edges: 0
            z: 100
            cursorShape: (edges & (Qt.LeftEdge | Qt.RightEdge)) && (edges & (Qt.TopEdge | Qt.BottomEdge))
                         ? ((edges === (Qt.LeftEdge | Qt.TopEdge) || edges === (Qt.RightEdge | Qt.BottomEdge)) ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor)
                         : (edges & (Qt.LeftEdge | Qt.RightEdge) ? Qt.SizeHorCursor : Qt.SizeVerCursor)
            onPressed: win.startSystemResize(edges)
        }
        Grip { edges: Qt.RightEdge; anchors { right: parent.right; top: parent.top; bottom: parent.bottom; topMargin: 10; bottomMargin: 10 } width: 4 }
        Grip { edges: Qt.LeftEdge; anchors { left: parent.left; top: parent.top; bottom: parent.bottom; topMargin: 10; bottomMargin: 10 } width: 4 }
        Grip { edges: Qt.BottomEdge; anchors { bottom: parent.bottom; left: parent.left; right: parent.right; leftMargin: 10; rightMargin: 10 } height: 4 }
        Grip { edges: Qt.TopEdge; anchors { top: parent.top; left: parent.left; right: parent.right; leftMargin: 10; rightMargin: 10 } height: 4 }
        Grip { edges: Qt.RightEdge | Qt.BottomEdge; anchors { right: parent.right; bottom: parent.bottom } width: 10; height: 10 }
        Grip { edges: Qt.LeftEdge | Qt.TopEdge; anchors { left: parent.left; top: parent.top } width: 10; height: 10 }
        Grip { edges: Qt.RightEdge | Qt.TopEdge; anchors { right: parent.right; top: parent.top } width: 10; height: 10 }
        Grip { edges: Qt.LeftEdge | Qt.BottomEdge; anchors { left: parent.left; bottom: parent.bottom } width: 10; height: 10 }

        // Trusted header
        Item {
            id: head
            anchors { top: parent.top; left: parent.left; right: parent.right }
            height: Theme.headH
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.OpenHandCursor
                onPressed: win.startSystemMove()
            }
            Text {
                anchors { left: parent.left; leftMargin: 16; right: closeBtn.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                text: win.request.title || I18n.tr("Choose a file")
                elide: Text.ElideRight
                color: Theme.inkBright
                font.family: Theme.fontUi
                font.pixelSize: Theme.fLabel
                font.weight: Font.Bold
                font.letterSpacing: Theme.track
                font.capitalization: Theme.caps
            }
            TextButton {
                id: closeBtn
                anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                text: "×"
                onClicked: win.finish("cancel", [])
            }
            Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Theme.line }
        }

        // Replaceable package area
        Item {
            id: pkgHolder
            anchors { top: head.bottom; left: parent.left; right: parent.right; bottom: foot.top }
            clip: true
        }

        // Trusted footer (save field, portal choices, filter selector, overwrite confirmation, Cancel / OK)
        Surface {
            id: foot
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: footCol.implicitHeight + 20
            color: Theme.sheet
            radius: Theme.rCtl; border.width: 0
            // Flatten top corners so footer joins the surface cleanly
            Rectangle { anchors { top: parent.top; left: parent.left; right: parent.right } height: Theme.radius; color: Theme.sheet }
            Rectangle { anchors { top: parent.top; left: parent.left; right: parent.right } height: 1; color: Theme.line }

            Column {
                id: footCol
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 16; rightMargin: 16 }
                spacing: 8

                // Inline overwrite confirmation bar (trusted)
                Surface {
                    visible: win.overwritePath !== ""
                    width: parent.width
                    height: visible ? Theme.rowH : 0
                    radius: Theme.rCtl
                    color: Theme.raised
                    border.width: 1
                    border.color: Theme.red
                    Text {
                        anchors { left: parent.left; leftMargin: 12; right: owBtns.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                        text: I18n.tr("File already exists. Overwrite?") + "  " + win.overwritePath.slice(win.overwritePath.lastIndexOf("/") + 1)
                        elide: Text.ElideMiddle
                        color: Theme.inkBright
                        font.family: Theme.fontUi
                        font.pixelSize: Theme.fBody
                    }
                    Row {
                        id: owBtns
                        anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                        spacing: 6
                        TextButton { text: I18n.tr("Keep"); onClicked: win.overwritePath = "" }
                        TextButton { text: I18n.tr("Overwrite"); on: true; onClicked: win.confirmOverwrite() }
                    }
                }

                // Inline save filename row
                Item {
                    visible: win.request.mode === "save"
                    width: parent.width
                    height: visible ? Theme.ctlH : 0
                    Text {
                        id: nameLbl
                        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                        text: I18n.tr("Name")
                        color: Theme.dim
                        font.family: Theme.fontUi
                        font.pixelSize: Theme.fLabel
                        font.letterSpacing: Theme.track
                        font.capitalization: Theme.caps
                    }
                    Field {
                        id: saveField
                        anchors { left: nameLbl.right; leftMargin: 12; right: parent.right; verticalCenter: parent.verticalCenter }
                        placeholder: I18n.tr("File name")
                        onAccepted: win.confirm()
                        onEdited: { win.overwritePath = ""; win.statusError = "" }
                    }
                }

                // Optional XDG Portal choices (checkboxes / combo options)
                Flow {
                    visible: (win.request.choices || []).length > 0
                    width: parent.width
                    spacing: 12
                    Repeater {
                        model: win.request.choices || []
                        delegate: Row {
                            id: chItem
                            required property var modelData
                            spacing: 6
                            readonly property bool isBool: !modelData.options || modelData.options.length === 0
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: chItem.modelData.label || chItem.modelData.id
                                color: Theme.dim
                                font.family: Theme.fontUi
                                font.pixelSize: Theme.fLabel
                            }
                            Toggle {
                                visible: chItem.isBool
                                anchors.verticalCenter: parent.verticalCenter
                                checked: win.choiceValues[chItem.modelData.id] === "true"
                                onToggled: on => {
                                    const next = Object.assign({}, win.choiceValues)
                                    next[chItem.modelData.id] = on ? "true" : "false"
                                    win.choiceValues = next
                                }
                            }
                            TextButton {
                                visible: !chItem.isBool
                                asWritten: true
                                text: {
                                    const opts = chItem.modelData.options || []
                                    const cur = win.choiceValues[chItem.modelData.id]
                                    for (let i = 0; i < opts.length; i++) if (opts[i][0] === cur) return opts[i][1]
                                    return opts.length > 0 ? opts[0][1] : ""
                                }
                                onClicked: {
                                    const opts = chItem.modelData.options || []
                                    if (opts.length === 0) return
                                    let idx = 0
                                    for (let i = 0; i < opts.length; i++) if (opts[i][0] === win.choiceValues[chItem.modelData.id]) { idx = i; break }
                                    const next = Object.assign({}, win.choiceValues)
                                    next[chItem.modelData.id] = opts[(idx + 1) % opts.length][0]
                                    win.choiceValues = next
                                }
                            }
                        }
                    }
                }

                // Action row: filter picker + status/selection summary + Cancel / Accept
                Item {
                    width: parent.width
                    height: Theme.ctlH

                    Row {
                        id: leftFoot
                        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                        spacing: 10

                        TextButton {
                            id: filterBtn
                            visible: (win.request.filters || []).length > 1
                            asWritten: true
                            text: {
                                const f = win.activeFilterObj()
                                return (f ? f.label : I18n.tr("All files")) + " ▾"
                            }
                            onClicked: win.filterMenuOpen = !win.filterMenuOpen
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: {
                                if (win.statusError !== "") return win.statusError
                                if (win.request.mode === "folder") return model.selectedPaths.length > 0 ? model.selectedPaths[0] : model.dir
                                if (model.selectedPaths.length > 1) return I18n.tr("{n} selected", { n: model.selectedPaths.length })
                                if (model.selectedPaths.length === 1) {
                                    const p = model.selectedPaths[0]
                                    return p.slice(p.lastIndexOf("/") + 1)
                                }
                                return model.truncated ? I18n.tr("Showing {n} of {total}", { n: model.entries.length, total: model.total }) : ""
                            }
                            width: Math.min(implicitWidth, Math.max(80, footCol.width - actionsRow.width - (filterBtn.visible ? filterBtn.width + 24 : 16)))
                            elide: Text.ElideMiddle
                            color: win.statusError !== "" ? Theme.redBright : Theme.dim
                            font.family: Theme.fontMono
                            font.pixelSize: Theme.fLabel
                        }
                    }

                    Row {
                        id: actionsRow
                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                        spacing: 8
                        TextButton {
                            text: I18n.tr("Cancel")
                            onClicked: win.finish("cancel", [])
                        }
                        TextButton {
                            text: win.request.accept_label || I18n.tr("Open")
                            on: true
                            enabled: win.canAccept()
                            onClicked: win.confirm()
                        }
                    }
                }
            }
        }

        // Filter dropdown menu anchored above filterBtn
        Surface {
            material: "menu"
            visible: win.filterMenuOpen
            z: 80
            anchors { left: foot.left; leftMargin: 16; bottom: foot.top; bottomMargin: 4 }
            width: 240
            height: filterCol.implicitHeight + 8
            Column {
                id: filterCol
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 4 }
                spacing: 2
                Repeater {
                    model: win.request.filters || []
                    delegate: Surface {
                        id: fItem
                        required property var modelData
                        readonly property bool active: modelData.id === model.currentFilter
                        width: parent.width
                        height: Theme.itemH
                        radius: Theme.radius * Style.row.radius; border.width: 0
                        color: (active ? Style.row.on : fMa.containsMouse ? Style.row.hover : Style.row).fill
                        Text {
                            anchors { left: parent.left; leftMargin: 10; right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                            text: fItem.modelData.label
                            elide: Text.ElideRight
                            color: (fItem.active ? Style.row.on : Style.row).text
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fBody
                        }
                        MouseArea {
                            id: fMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                win.filterMenuOpen = false
                                model.setFilter(fItem.modelData.id)
                            }
                        }
                    }
                }
            }
        }
    }
}
