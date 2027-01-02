import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.Layouts
import Kvarts 1.0
import Kvarts.Controls 1.0

// Kvarts window overview (`overview` slot, popup = "overview"):
// Live thumbnail grid of open windows with instant search, keyboard navigation, and middle-click / Ctrl+W close.
PanelWindow {
    id: win
    visible: Shell.isOpen("overview") || fx.active
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-overview"
    WlrLayershell.keyboardFocus: Shell.isOpen("overview") ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Theme.scrim(Config.get("overview.kvarts.dim", 60) / 100 * fx.p)

    property string query: ""
    property int current: 0
    // the pointer chooses only when it really moves: a card under a resting pointer must not take the keyboard's choice
    property point pointer: Qt.point(-1, -1)
    function pointerMoved(area, m) {
        const p = area.mapToItem(stage, m.x, m.y), first = pointer.x < 0
        const moved = Math.abs(p.x - pointer.x) + Math.abs(p.y - pointer.y) >= 2
        if (first || moved) pointer = p
        return !first && moved
    }

    readonly property var items: {
        if (!win.visible) return []
        const q = query.trim().toLowerCase()
        const list = Windows.taskbar
        if (!q) return list
        return list.filter(w =>
            String(w.title || "").toLowerCase().includes(q) ||
            String(w.app || "").toLowerCase().includes(q)
        )
    }

    onItemsChanged: {
        if (current >= items.length) current = Math.max(0, items.length - 1)
    }

    function close() { Shell.close("overview") }
    function activate(id) {
        if (!id) return
        close()
        Windows.activate(id)
    }
    function refreshThumbs() {
        const ids = Windows.taskbar.map(w => w.id)
        if (ids.length) Windows.requestThumbnails(ids)
    }

    Connections {
        target: Shell
        function onPopupChanged() {
            if (Shell.isOpen("overview")) {
                win.query = ""
                searchField.text = ""
                win.pointer = Qt.point(-1, -1)
                const idx = win.items.findIndex(w => w.id === Windows.active)
                win.current = idx >= 0 ? idx : 0
                win.refreshThumbs()
                searchField.forceActiveFocus()
            }
        }
    }

    Fx { id: fx; target: stage; event: "launcher"; shown: Shell.isOpen("overview") }

    // Click outside cards to close
    MouseArea {
        anchors.fill: parent
        onClicked: win.close()
    }

    Item {
        id: stage
        anchors.fill: parent
        anchors.margins: 36
        opacity: fx.p
        scale: 0.97 + 0.03 * fx.p

        // Search bar at top center
        Surface {
            material: "popup"
            id: searchBox
            anchors.top: parent.top
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(420, parent.width)
            height: 42
            radius: Theme.rCtl
            border.width: Theme.border
            border.color: searchField.activeFocus ? Theme.accent : Theme.line

            MouseArea { anchors.fill: parent } // absorb clicks

            TextInput {
                id: searchField
                anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
                verticalAlignment: TextInput.AlignVCenter
                color: Theme.inkBright
                font.family: Theme.fontUi
                font.pixelSize: Theme.fRow
                clip: true
                text: win.query
                onTextEdited: { win.query = text; win.current = 0 }

                Keys.onEscapePressed: {
                    if (win.query !== "") { win.query = ""; text = "" }
                    else win.close()
                }
                Keys.onReturnPressed: if (win.items[win.current]) win.activate(win.items[win.current].id)
                Keys.onEnterPressed:  if (win.items[win.current]) win.activate(win.items[win.current].id)
                Accessible.name: I18n.tr("Filter windows…")
                // with words in the field, Left, Right, Home, End and Delete are the field's
                Keys.onLeftPressed: e => { if (text !== "") e.accepted = false; else if (win.items.length) win.current = (win.current - 1 + win.items.length) % win.items.length }
                Keys.onRightPressed: e => { if (text !== "") e.accepted = false; else if (win.items.length) win.current = (win.current + 1) % win.items.length }
                Keys.onUpPressed: {
                    if (!win.items.length) return
                    const cols = Math.max(1, grid.cols)
                    win.current = (win.current - cols + win.items.length) % win.items.length
                }
                Keys.onDownPressed: {
                    if (!win.items.length) return
                    const cols = Math.max(1, grid.cols)
                    win.current = (win.current + cols) % win.items.length
                }
                Keys.onPressed: e => {
                    if (e.key !== Qt.Key_W || !(e.modifiers & Qt.ControlModifier)) return
                    e.accepted = true
                    if (!e.isAutoRepeat && win.items[win.current]) Windows.close(win.items[win.current].id)
                }
            }
            Text {
                anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                visible: searchField.text === ""
                text: I18n.tr("Filter windows…")
                color: Theme.faint
                font.family: Theme.fontUi
                font.pixelSize: Theme.fBody
            }
        }

        // Empty state, on a plane of its own: the dimmed screen under it can be of any colour
        Surface {
            material: "popup"
            anchors.centerIn: parent
            visible: win.items.length === 0
            width: Math.min(parent.width, empty.implicitWidth + 2 * Theme.s4); height: empty.implicitHeight + 2 * Theme.s3
            Text {
                id: empty
                anchors.centerIn: parent
                text: win.query === "" ? I18n.tr("No open windows") : I18n.tr("No matching windows")
                color: Theme.ink
                font.family: Theme.fontUi
                font.pixelSize: Theme.fTitle
            }
        }

        // the keys, quietly, at the foot
        Surface {
            material: "tip"
            id: keysLine
            anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
            width: Math.min(parent.width, keysText.implicitWidth + 2 * Theme.s3); height: keysText.implicitHeight + Theme.s2 * 2
            MouseArea { anchors.fill: parent }
            Text {
                id: keysText
                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width - 2 * Theme.s3); elide: Text.ElideRight
                text: I18n.tr("Arrows choose · Enter opens · Ctrl+W closes the window · Esc leaves")
                color: Theme.dim
                font.family: Theme.fontUi
                font.pixelSize: Theme.fNote
            }
        }

        // Responsive window grid
        GridView {
            id: grid
            readonly property int cols: Math.max(1, Math.min(4, Math.floor(width / 290)))
            anchors {
                top: searchBox.bottom
                topMargin: 24
                left: parent.left
                right: parent.right
                bottom: keysLine.top
                bottomMargin: Theme.s3
            }
            clip: true
            cellWidth: Math.floor(width / cols)
            cellHeight: Math.round(cellWidth * 0.62) + 38
            model: win.items
            currentIndex: win.current

            delegate: Item {
                id: cell
                required property var modelData
                required property int index
                width: grid.cellWidth
                height: grid.cellHeight

                readonly property bool selected: index === win.current
                readonly property bool isActive: modelData.id === Windows.active
                readonly property string thumbUrl: Windows.thumbnails[modelData.id] || ""

                Surface {
                    id: card
                    anchors.fill: parent
                    anchors.margins: 8
                    radius: Theme.rCtl
                    color: Theme.sheet
                    Accessible.role: Accessible.ListItem
                    Accessible.name: cell.modelData.title || cell.modelData.app || ""
                    Accessible.selectable: true
                    Accessible.selected: cell.selected
                    Accessible.onPressAction: win.activate(cell.modelData.id)
                    border.width: cell.selected ? Style.tile.on.line_width : Theme.border
                    border.color: cell.selected ? Style.tile.on.line : (cell.isActive ? Theme.ink : Theme.line)

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        cursorShape: Qt.PointingHandCursor
                        onPositionChanged: m => { if (win.pointerMoved(this, m)) win.current = cell.index }
                        onClicked: mouse => {
                            if (mouse.button === Qt.MiddleButton) Windows.close(cell.modelData.id)
                            else win.activate(cell.modelData.id)
                        }
                    }

                    // Header row: app icon + title + close button
                    RowLayout {
                        id: hdr
                        anchors { top: parent.top; left: parent.left; right: parent.right; margins: 8 }
                        height: 24
                        spacing: 8

                        AppIcon {
                            app: cell.modelData.app || ""
                            icon: cell.modelData.icon || ""
                            size: 18
                            Layout.preferredWidth: 18
                            Layout.preferredHeight: 18
                        }
                        Text {
                            Layout.fillWidth: true
                            text: cell.modelData.title || cell.modelData.app || ""
                            color: cell.selected ? Theme.inkBright : Theme.ink
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fBody
                            elide: Text.ElideRight
                        }
                        Icon { visible: !!cell.modelData.hidden; size: 16; name: "view-hidden-symbolic"; color: Theme.dim }
                        Surface {
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: Theme.rTag; border.width: 0
                            color: closeArea.hovered ? Theme.red : "transparent"
                            Glide { on: closeArea.hovered }
                            Text {
                                anchors.centerIn: parent
                                text: "×"
                                color: closeArea.hovered ? Theme.inkBright : Theme.faint
                                font.pixelSize: Theme.fRow
                            }
                            HitArea {
                                id: closeArea
                                anchors.fill: parent
                                tabFocus: false      // the keyboard stays in the field; Ctrl+W closes
                                pointing: true
                                name: I18n.tr("Close window")
                                tip: name
                                onClicked: Windows.close(cell.modelData.id)
                            }
                        }
                    }

                    // Thumbnail preview
                    Surface {
                        anchors {
                            top: hdr.bottom
                            topMargin: 6
                            left: parent.left
                            right: parent.right
                            bottom: parent.bottom
                            leftMargin: 8
                            rightMargin: 8
                            bottomMargin: 8
                        }
                        radius: Theme.rTag; border.width: 0
                        color: Theme.well
                        clip: true

                        Image {
                            anchors.fill: parent
                            source: win.visible ? cell.thumbUrl : ""
                            fillMode: Image.PreserveAspectFit
                            sourceSize: Qt.size(Math.max(1, Math.ceil(grid.cellWidth * Screen.devicePixelRatio)),
                                                Math.max(1, Math.ceil(grid.cellHeight * Screen.devicePixelRatio)))
                            cache: false
                            asynchronous: true
                            smooth: true
                            mipmap: true
                            visible: status === Image.Ready
                        }
                        AppIcon {
                            anchors.centerIn: parent
                            visible: cell.thumbUrl === ""
                            app: cell.modelData.app || ""
                            icon: cell.modelData.icon || ""
                            size: 48
                        }
                    }
                }
            }
        }
    }
}
