import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Fullscreen overlay host for ScreenPick (region / window / output selection).
// Displays frozen workspace image when provided and holds exclusive keyboard focus.
Item {
    id: root
    property string activeMode: "region"

    Component.onCompleted: {
        ScreenPickerHost.serve()
        if (req && Array.isArray(req.modes) && req.modes.length > 0) {
            activeMode = req.modes[0]
        }
    }

    readonly property var req: ScreenPickerHost.request
    readonly property bool isRecord: req !== null && req.record === true
    // a click shares at once: it has to be said before it is made
    readonly property bool isShare: asker !== "" && req.title !== "Screenshot"
    // another program asks: the user has to know which one before showing it anything
    readonly property string asker: {
        if (!req || req.app === null || req.app === undefined) return ""
        const who = Privacy.appName(req.app)
        return req.title === "Screenshot" ? I18n.tr("%1 asks for a screenshot").arg(who) : I18n.tr("%1 wants to see your screen").arg(who)
    }
    readonly property bool recAudioSystem: Config.get("record.audio_system", true)
    readonly property bool recAudioMic: Config.get("record.audio_mic", false)
    readonly property bool recCursor: Config.get("record.cursor", true)
    readonly property string recFps: String(Config.get("record.fps", "60"))
    // what the arrows stand on: a screen or a window, "" while the pointer chooses
    property string kbScreen: ""
    property string kbWindow: ""
    property bool fpsOpen: false
    onActiveModeChanged: { kbScreen = ""; kbWindow = "" }
    function step(by) {
        if (activeMode === "output") {
            const all = Array.from(Quickshell.screens).sort((a, b) => a.x - b.x || a.y - b.y).map(o => o.name)
            const at = all.indexOf(kbScreen)
            kbScreen = all[at < 0 ? 0 : (at + by + all.length) % all.length] || ""
        } else if (activeMode === "window") {
            const all = (Windows.taskbar || []).filter(w => !w.minimized).sort((a, b) => a.x - b.x || a.y - b.y).map(w => w.id)
            const at = all.indexOf(kbWindow)
            kbWindow = all.length === 0 ? "" : all[at < 0 ? 0 : (at + by + all.length) % all.length]
        }
    }
    function takeKb() {
        if (activeMode === "output" && kbScreen !== "") {
            accept({ kind: "output", name: kbScreen })
        } else if (activeMode === "window") {
            const w = (Windows.taskbar || []).find(x => x.id === kbWindow)
            if (w) accept({ kind: "window", id: w.id, title: w.title || "", output: w.output })
        }
    }
    onReqChanged: {
        kbScreen = ""
        kbWindow = ""
        fpsOpen = false
        if (req && Array.isArray(req.modes) && req.modes.length > 0) {
            activeMode = req.modes[0]
        }
    }

    function accept(result) {
        if (!root.req) return
        ScreenPickerHost.answer(root.req.id, result, "accept")
    }

    function cancel() {
        if (!root.req) return
        ScreenPickerHost.answer(root.req.id, null, "cancel")
    }

    Variants {
        model: root.req ? Quickshell.screens : []
        delegate: PanelWindow {
            id: win
            required property var modelData
            screen: modelData
            color: "transparent"
            readonly property bool glass: false     // the frozen screen is in this window, there is nothing behind it to blur
            WlrLayershell.namespace: "kvarts-screen-pick"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
            WlrLayershell.exclusionMode: ExclusionMode.Ignore
            anchors.top: true
            anchors.bottom: true
            anchors.left: true
            anchors.right: true

            property bool dragging: false
            property real startX: 0
            property real startY: 0
            property real curX: 0
            property real curY: 0
            property var hoveredWin: null
            property bool screenHovered: false
            readonly property bool screenLit: root.kbScreen !== "" ? root.kbScreen === win.screen.name : screenHovered
            readonly property var litWindow: root.kbWindow === "" ? hoveredWin
                : (Windows.taskbar || []).find(w => w.id === root.kbWindow && w.output === win.screen.name) || null

            readonly property real selX: Math.min(startX, curX)
            readonly property real selY: Math.min(startY, curY)
            readonly property real selW: Math.abs(curX - startX)
            readonly property real selH: Math.abs(curY - startY)
            readonly property bool hasSelection: root.activeMode === "region" && dragging && selW > 1 && selH > 1

            function windowAt(lx, ly) {
                const gx = win.screen.x + lx
                const gy = win.screen.y + ly
                const list = Windows.taskbar || []
                let hit = null
                for (let i = list.length - 1; i >= 0; i--) {
                    const w = list[i]
                    if (w.minimized || w.output !== win.screen.name) continue
                    if (gx >= w.x && gx <= w.x + w.w && gy >= w.y && gy <= w.y + w.h) {
                        if (w.id === Windows.active) return w
                        if (!hit) hit = w
                    }
                }
                return hit
            }

            FocusScope {
                anchors.fill: parent
                focus: true

                Keys.onPressed: event => {
                    if (event.key === Qt.Key_Escape) {
                        if (root.fpsOpen) root.fpsOpen = false
                        else root.cancel()
                    } else if (event.key === Qt.Key_Left || event.key === Qt.Key_Up) {
                        root.step(-1)
                    } else if (event.key === Qt.Key_Right || event.key === Qt.Key_Down) {
                        root.step(1)
                    } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                        root.takeKb()
                    } else if (event.key === Qt.Key_1 && root.req && root.req.modes.length >= 1) {
                        root.activeMode = root.req.modes[0]
                    } else if (event.key === Qt.Key_2 && root.req && root.req.modes.length >= 2) {
                        root.activeMode = root.req.modes[1]
                    } else if (event.key === Qt.Key_3 && root.req && root.req.modes.length >= 3) {
                        root.activeMode = root.req.modes[2]
                    }
                    // Swallow every key so nothing leaks to the app underneath
                    event.accepted = true
                }

                // Frozen workspace frame (when taking a screenshot)
                Image {
                    readonly property string freezeUrl: (root.req && root.req.freeze) ? ("file://" + root.req.freeze) : ""
                    visible: freezeUrl !== ""
                    source: freezeUrl
                    cache: false
                    smooth: false
                    x: -win.screen.x
                    y: -win.screen.y
                    width: sourceSize.width
                    height: sourceSize.height
                }

                // Scrim: full-screen when no selection, or 4 rectangles around the bright cutout
                Rectangle {
                    visible: !win.hasSelection
                    anchors.fill: parent
                    color: root.activeMode === "output" && win.screenLit ? "#28000000" : "#58000000"   // data: black over the screen, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection
                    x: 0; y: 0; width: parent.width; height: win.selY
                    color: "#66000000"   // data: black over the screen, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection
                    x: 0; y: win.selY + win.selH; width: parent.width; height: parent.height - (win.selY + win.selH)
                    color: "#66000000"   // data: black over the screen, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection
                    x: 0; y: win.selY; width: win.selX; height: win.selH
                    color: "#66000000"   // data: black over the screen, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection
                    x: win.selX + win.selW; y: win.selY; width: parent.width - (win.selX + win.selW); height: win.selH
                    color: "#66000000"   // data: black over the screen, whatever the theme
                }

                // Output mode highlight border
                Rectangle {     // own: an outline, not a plate
                    anchors.fill: parent
                    visible: root.activeMode === "output" && win.screenLit
                    color: "transparent"
                    border.color: Theme.accent
                    border.width: 3

                    Surface {
                        material: "tip"
                        anchors.centerIn: parent
                        width: outLabel.implicitWidth + 28
                        height: outLabel.implicitHeight + 16
                        Text {
                            id: outLabel
                            anchors.centerIn: parent
                            text: win.screen.name + "  " + win.screen.width + "×" + win.screen.height
                            color: Theme.inkBright
                            font.family: Theme.fontMono
                            font.pixelSize: Theme.fBody
                        }
                    }
                }

                // Window mode highlight box
                Rectangle {
                    visible: root.activeMode === "window" && win.litWindow !== null
                    x: win.litWindow ? (win.litWindow.x - win.screen.x) : 0
                    y: win.litWindow ? (win.litWindow.y - win.screen.y) : 0
                    width: win.litWindow ? win.litWindow.w : 0
                    height: win.litWindow ? win.litWindow.h : 0
                    color: "#22ffffff"   // data: a white wash over another program's window
                    border.color: Theme.accent
                    border.width: 2
                    radius: {
                        if (win.litWindow && (win.litWindow.maximized || win.litWindow.fullscreen)) return 0
                        const r = Number(Config.get("wm.deco_radius", -1))
                        return r >= 0 ? r : Theme.radius
                    }

                    Surface {
                        material: "tip"
                        anchors.centerIn: parent
                        visible: win.litWindow !== null
                        width: Math.min(parent.width - 16, Math.max(winTitle.implicitWidth, secretNote.visible ? secretNote.implicitWidth : 0) + 24)
                        height: winTitle.implicitHeight + 14 + (secretNote.visible ? secretNote.implicitHeight + 4 : 0)
                        Text {
                            id: winTitle
                            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 7 }
                            width: parent.width - 16
                            elide: Text.ElideRight
                            horizontalAlignment: Text.AlignHCenter
                            text: win.litWindow ? (win.litWindow.title || win.litWindow.app || win.litWindow.id) : ""
                            color: Theme.inkBright
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fBody
                        }
                        // hidden windows are left out of a screen share, but sharing the window itself shows it
                        Text {
                            id: secretNote
                            visible: !!win.litWindow && !!win.litWindow.hidden
                            anchors { horizontalCenter: parent.horizontalCenter; top: winTitle.bottom; topMargin: 4 }
                            width: parent.width - 16
                            elide: Text.ElideRight
                            horizontalAlignment: Text.AlignHCenter
                            text: I18n.tr("This window is hidden. If you share it, it will be seen.")
                            color: Theme.redBright
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fNote
                        }
                    }
                }

                // Region mode crisp border + dimensions badge
                Rectangle {     // own: an outline, not a plate
                    visible: win.hasSelection
                    x: win.selX
                    y: win.selY
                    width: win.selW
                    height: win.selH
                    color: "transparent"
                    border.color: Theme.accent
                    border.width: 2

                    Surface {
                        material: "tip"
                        anchors.left: parent.left
                        anchors.top: parent.bottom
                        anchors.topMargin: 6
                        radius: Theme.rTag
                        width: dimText.implicitWidth + 14
                        height: dimText.implicitHeight + 8
                        Text {
                            id: dimText
                            anchors.centerIn: parent
                            text: Math.round(win.selW) + " × " + Math.round(win.selH)
                            color: Theme.inkBright
                            font.family: Theme.fontMono
                            font.pixelSize: Theme.fNote
                        }
                    }
                }

                // Fullscreen pointer handler
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: root.activeMode === "region" ? Qt.CrossCursor : Qt.PointingHandCursor

                    onEntered: win.screenHovered = true
                    onExited: {
                        win.screenHovered = false
                        win.hoveredWin = null
                    }
                    onPositionChanged: mouse => {
                        root.kbScreen = ""
                        root.kbWindow = ""
                        if (root.activeMode === "region" && win.dragging) {
                            win.curX = mouse.x
                            win.curY = mouse.y
                        } else if (root.activeMode === "window") {
                            win.hoveredWin = win.windowAt(mouse.x, mouse.y)
                        }
                    }
                    onPressed: mouse => {
                        if (root.fpsOpen) { root.fpsOpen = false; return }
                        if (mouse.button === Qt.RightButton) {
                            root.cancel()
                            return
                        }
                        if (root.activeMode === "region") {
                            win.dragging = true
                            win.startX = mouse.x
                            win.startY = mouse.y
                            win.curX = mouse.x
                            win.curY = mouse.y
                        } else if (root.activeMode === "output") {
                            root.accept({ kind: "output", name: win.screen.name })
                        } else if (root.activeMode === "window") {
                            const w = win.windowAt(mouse.x, mouse.y)
                            if (w) {
                                root.accept({
                                    kind: "window",
                                    id: w.id,
                                    title: w.title || "",
                                    output: win.screen.name
                                })
                            }
                        }
                    }
                    onReleased: mouse => {
                        if (mouse.button === Qt.LeftButton && root.activeMode === "region" && win.dragging) {
                            win.dragging = false
                            const rw = Math.round(win.selW)
                            const rh = Math.round(win.selH)
                            if (rw >= 4 && rh >= 4) {
                                root.accept({
                                    kind: "region",
                                    output: win.screen.name,
                                    x: Math.round(win.screen.x + win.selX),
                                    y: Math.round(win.screen.y + win.selY),
                                    w: rw,
                                    h: rh
                                })
                            }
                        }
                    }
                }

                // Floating mode toolbar at top-center
                Surface {
                    material: "menu"
                    id: modeBar
                    anchors.top: parent.top
                    anchors.topMargin: 20
                    anchors.horizontalCenter: parent.horizontalCenter
                    z: 20
                    radius: Theme.rCtl
                    width: barRow.implicitWidth + 20
                    height: 38

                    MouseArea { anchors.fill: parent }

                    Row {
                        id: barRow
                        anchors.centerIn: parent
                        spacing: 6

                        Text {
                            visible: text !== ""
                            text: root.asker || (root.isRecord ? I18n.tr("Screen recording") : root.req ? root.req.title : "")
                            textFormat: Text.PlainText
                            color: Theme.inkBright
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fNote
                            font.weight: Font.DemiBold
                            anchors.verticalCenter: parent.verticalCenter
                            rightPadding: 6
                        }

                        Repeater {
                            model: root.req ? root.req.modes : []
                            delegate: Surface {
                                required property string modelData
                                readonly property bool active: root.activeMode === modelData
                                radius: Theme.radius * Style.tabs.plate_radius; border.width: 0
                                color: active ? Style.tabs.on.plate : (tabArea.containsMouse ? Style.button.fill : Style.tabs.plate)
                                Glide { on: tabArea.containsMouse }
                                width: tabLbl.implicitWidth + 18
                                height: 26
                                anchors.verticalCenter: parent.verticalCenter

                                Text {
                                    id: tabLbl
                                    anchors.centerIn: parent
                                    text: modelData === "region" ? I18n.trc("screen pick", "Region")
                                        : modelData === "window" ? I18n.trc("screen pick", "Window")
                                        : I18n.trc("screen pick", "Screen")
                                    color: active ? Theme.inkBright : Theme.ink
                                    font.family: Theme.fontUi
                                    font.pixelSize: Theme.fNote
                                    font.weight: active ? Font.DemiBold : Font.Normal
                                }

                                MouseArea {
                                    id: tabArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.activeMode = modelData
                                }
                            }
                        }

                        Surface {
                            radius: Theme.rTag; border.width: 0
                            color: escArea.containsMouse ? Theme.well : "transparent"
                            Glide { on: escArea.containsMouse }
                            width: escLbl.implicitWidth + 14
                            height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            Text {
                                id: escLbl
                                anchors.centerIn: parent
                                text: "Esc"
                                color: Theme.faint
                                font.family: Theme.fontMono
                                font.pixelSize: Theme.fLabel
                            }
                            MouseArea {
                                id: escArea
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.cancel()
                            }
                        }
                    }
                }

                Surface {
                    material: "menu"
                    visible: root.isShare
                    anchors.top: modeBar.bottom
                    anchors.topMargin: 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    z: 20
                    radius: Theme.rCtl
                    width: shareNote.implicitWidth + 20
                    height: shareNote.implicitHeight + 12
                    MouseArea { anchors.fill: parent }
                    Text {
                        id: shareNote
                        anchors.centerIn: parent
                        text: root.activeMode === "region" ? I18n.tr("Sharing starts as soon as the area is drawn")
                            : I18n.tr("A click or Enter starts sharing at once; arrows choose")
                        color: Theme.ink
                        font.family: Theme.fontUi
                        font.pixelSize: Theme.fNote
                    }
                }

                // Recording options toolbar (shown below modeBar when recording video)
                Surface {
                    material: "menu"
                    id: recBar
                    visible: root.isRecord
                    anchors.top: modeBar.bottom
                    anchors.topMargin: 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    z: 20
                    radius: Theme.rCtl
                    width: recRow.implicitWidth + 20
                    height: 36

                    MouseArea { anchors.fill: parent }

                    Row {
                        id: recRow
                        anchors.centerIn: parent
                        spacing: 6

                        // System audio toggle
                        Surface {
                            radius: Theme.rTag
                            color: root.recAudioSystem ? Style.button.on.fill : (sysMa.containsMouse ? Theme.well : "transparent")
                            Glide { on: sysMa.containsMouse }
                            border.width: root.recAudioSystem ? 0 : Theme.border
                            border.color: Style.button.line
                            width: sysInner.implicitWidth + 16
                            height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            Row {
                                id: sysInner
                                anchors.centerIn: parent
                                spacing: 6
                                Icon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: "audio-volume-high"
                                    size: 14
                                    color: root.recAudioSystem ? Style.button.on.text : Theme.dim
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: I18n.tr("System sound")
                                    color: root.recAudioSystem ? Style.button.on.text : Theme.inkBright
                                    font.family: Theme.fontUi
                                    font.pixelSize: Theme.fNote
                                    font.weight: root.recAudioSystem ? Font.DemiBold : Font.Normal
                                }
                            }
                            MouseArea {
                                id: sysMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Config.set("record.audio_system", !root.recAudioSystem)
                            }
                        }

                        // Microphone toggle
                        Surface {
                            radius: Theme.rTag
                            color: root.recAudioMic ? Style.button.on.fill : (micMa.containsMouse ? Theme.well : "transparent")
                            Glide { on: micMa.containsMouse }
                            border.width: root.recAudioMic ? 0 : Theme.border
                            border.color: Style.button.line
                            width: micInner.implicitWidth + 16
                            height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            Row {
                                id: micInner
                                anchors.centerIn: parent
                                spacing: 6
                                Icon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: "audio-input-microphone"
                                    size: 14
                                    color: root.recAudioMic ? Style.button.on.text : Theme.dim
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: I18n.tr("Microphone")
                                    color: root.recAudioMic ? Style.button.on.text : Theme.inkBright
                                    font.family: Theme.fontUi
                                    font.pixelSize: Theme.fNote
                                    font.weight: root.recAudioMic ? Font.DemiBold : Font.Normal
                                }
                            }
                            Tip {
                                text: !root.recAudioMic && Config.get("record.replay_mode", "games") !== "off"
                                    ? I18n.tr("Switching it on starts the replay anew: the kept moments are lost") : ""
                                hovered: micMa.containsMouse
                            }
                            MouseArea {
                                id: micMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Config.set("record.audio_mic", !root.recAudioMic)
                            }
                        }

                        // Cursor toggle
                        Surface {
                            radius: Theme.rTag
                            color: root.recCursor ? Style.button.on.fill : (curMa.containsMouse ? Theme.well : "transparent")
                            Glide { on: curMa.containsMouse }
                            border.width: root.recCursor ? 0 : Theme.border
                            border.color: Style.button.line
                            width: curInner.implicitWidth + 16
                            height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            Row {
                                id: curInner
                                anchors.centerIn: parent
                                spacing: 6
                                Icon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: "input-mouse"
                                    size: 14
                                    color: root.recCursor ? Style.button.on.text : Theme.dim
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: I18n.tr("Pointer")
                                    color: root.recCursor ? Style.button.on.text : Theme.inkBright
                                    font.family: Theme.fontUi
                                    font.pixelSize: Theme.fNote
                                    font.weight: root.recCursor ? Font.DemiBold : Font.Normal
                                }
                            }
                            MouseArea {
                                id: curMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Config.set("record.cursor", !root.recCursor)
                            }
                        }

                        // the frame rate: a click opens the list under it
                        Surface {
                            id: fpsBtn
                            radius: Theme.rTag
                            color: fpsMa.containsMouse || root.fpsOpen ? Theme.raised : Theme.well
                            Glide { on: fpsMa.containsMouse }
                            border.width: 1
                            border.color: Theme.line
                            width: fpsLbl.implicitWidth + 16
                            height: 26
                            anchors.verticalCenter: parent.verticalCenter
                            Text {
                                id: fpsLbl
                                anchors.centerIn: parent
                                text: root.recFps + " FPS"
                                color: Theme.inkBright
                                font.family: Theme.fontMono
                                font.pixelSize: Theme.fLabel
                            }
                            MouseArea {
                                id: fpsMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.fpsOpen = !root.fpsOpen
                            }
                        }
                    }
                }

                Surface {
                    material: "menu"
                    visible: root.isRecord && root.fpsOpen
                    x: recBar.x + recBar.width - width
                    y: recBar.y + recBar.height + 6
                    z: 21
                    width: 130
                    height: fpsList.implicitHeight + 12
                    radius: Theme.rCtl
                    MouseArea { anchors.fill: parent }
                    Column {
                        id: fpsList
                        x: 6; y: 6
                        width: parent.width - 12
                        Repeater {
                            model: ["30", "60", "120", "144"]
                            delegate: MenuRow {
                                required property string modelData
                                text: modelData + " FPS"
                                current: root.recFps === modelData
                                activeFocusOnTab: false
                                onClicked: { Config.set("record.fps", modelData); root.fpsOpen = false }
                            }
                        }
                    }
                }
            }
        }
    }
}
