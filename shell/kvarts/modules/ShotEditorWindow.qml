import Quickshell
import Quickshell.Wayland
import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import Kvarts 1.0
import Kvarts.Controls 1.0
import "annot.js" as Annot

// Unified Spectacle/Flameshot-style in-place screenshot overlay & annotation editor.
// - Freezes all monitors at full 1:1 resolution immediately on Meta+Shift+S.
// - LMB: initial selection, then active annotation tool (or resize handles). With the whole screen taken at the start
//   it is still the initial selection, until a tool is chosen.
// - RMB: change/redraw selection at any time from anywhere.
// - A window or the whole screen instead of an area: the bar at the top, or the two buttons beside the tools.
// - Everything drawn stays editable: take it to move it, pull its handles, double click a text (one click with the
//   text tool) to change it, Delete removes it. Ctrl draws a new one on top of it instead. With the pen and the marker
//   nothing is taken (one writes over what is there), the frame tool takes everything.
// - Blur: true pixelation mosaic directly over frozen pixels.
// - QR detection: scans selected area via zbarimg, renders clickable green frame + open/copy button
//   (pure QML overlay — NEVER burned into saved/copied screenshots).
// - Exclusive keyboard focus; closes ONLY on Save (Ctrl+S), image search (Ctrl+G), Esc, or Close button.
Item {
    id: root
    readonly property string freezePath: ScreenPickerHost.editPath
    readonly property string freezeUrl: freezePath !== "" ? ("file://" + freezePath) : ""
    readonly property string blurUrl: freezePath !== "" ? ("file://" + freezePath.replace(/\.png$/, "-blur.png")) : ""
    property string activeScreen: ""
    property int exportSeq: 0
    property string mode: ScreenPickerHost.editMode   // "region" or "window": what a click takes; "screen" and "picture" only at the start

    onFreezePathChanged: {
        if (freezePath === "") activeScreen = ""
        mode = ScreenPickerHost.editMode
    }

    function closeAll() {
        activeScreen = ""
        ScreenPickerHost.closeEdit()
    }
    // Esc, the cross and the ESC chip: marks that were neither saved nor copied are asked about first
    function askClose() {
        const held = screens.instances.find(w => w.unkept)
        if (!held) { closeAll(); return }
        activeScreen = held.screen.name
        if (held.before) held.select(held.before.x, held.before.y, held.before.w, held.before.h)
        else if (!held.hasSelection) held.selectFullScreen()
        held.styleOpen = false
        held.ocrMenuOpen = false
        held.asking = "close"
    }

    // Saving and copying: the editor stays until the picture is known to be kept
    property var keeping: null
    function keep(job) {
        if (keeping) return
        keeping = job
        keeper.command = ["kvarts-shot", job.action, job.path]
        keeper.running = true
    }
    Process {
        id: keeper
        stdout: StdioCollector {
            onStreamFinished: {
                const job = root.keeping, at = text.trim()
                root.keeping = null
                if (!job) return
                if (at === "") {
                    job.win.showToast(job.action === "save" ? I18n.tr("Not saved: see the notification") : I18n.tr("Not copied: see the notification"))
                } else if (job.action === "copy") {
                    job.win.kept = job.items
                    job.win.showToast(I18n.tr("Copied to the clipboard ✓"))
                } else {
                    if (Anim.on && !Anim.less && Config.get("notifications.shots_fly", true))
                        ScreenPickerHost.flight = { screen: job.win.screen, path: at, x: job.x, y: job.y, w: job.w, h: job.h }
                    root.closeAll()
                }
            }
        }
    }

    Variants {
        id: screens
        model: root.freezePath !== "" ? Quickshell.screens : []
        delegate: PanelWindow {
            id: win
            required property var modelData
            screen: modelData
            color: "transparent"
            readonly property bool glass: false     // the frozen screen is in this window, there is nothing behind it to blur
            WlrLayershell.namespace: "kvarts-shot-editor"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: (root.activeScreen === "" || win.isActive) ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            WlrLayershell.exclusionMode: ExclusionMode.Ignore
            anchors.top: true
            anchors.bottom: true
            anchors.left: true
            anchors.right: true

            readonly property bool isActive: root.activeScreen === win.screen.name
            onIsActiveChanged: if (isActive) keyScope.forceActiveFocus()

            // Selection rectangle in screen-local coordinates
            property bool hasSelection: false
            property bool selecting: false
            property real selX: 0
            property real selY: 0
            property real selW: 0
            property real selH: 0
            property real dragStartX: 0
            property real dragStartY: 0
            property bool aiming: false            // picking a window, and one is under the pointer: sel* show it
            property var before: null              // the selection to return to when no window is picked

            // Move / resize handle drag state
            property string handleMode: ""
            property real origX: 0
            property real origY: 0
            property real origW: 0
            property real origH: 0

            // Annotation tools
            property string tool: "arrow"
            property bool toolChosen: false        // the user took a tool (or a colour): a drag draws
            // the whole screen is taken and nothing was done with it yet: a drag selects an area in it, like the first one
            readonly property bool whole: hasSelection && !toolChosen && items.length === 0 && past.length === 0
                && selX === 0 && selY === 0 && selW === win.screen.width && selH === win.screen.height
            property bool fromWhole: false         // that drag is under way: a mere click keeps the whole screen
            property string strokeColor: "#e2342a"     // data: a pen colour, one of the swatches
            property int strokeWidth: 4
            property bool styleOpen: false
            property var items: []
            property var past: []                  // `items` before each change
            property var redoStack: []
            property var kept: null                // `items` as they were last saved or copied
            readonly property bool unkept: (items.length > 0 && items !== kept) || (editingText && textInput.text.trim() !== "")
            property string asking: ""             // the question that is open: "close", "search" or none
            property int picked: -1                // the item with handles
            property bool pickedFresh: false       // it was just drawn: a new colour is meant for the next one
            readonly property var pickedItem: picked >= 0 && picked !== textIndex ? (items[picked] || null) : null
            property var grab: null                // being moved or resized: { it, items, handle, x, y, moved }
            onToolChanged: picked = -1
            property var draft: null
            property bool imageLoaded: false
            property bool blurLoaded: false
            property real freezeW: 1
            property real freezeH: 1
            property real blurW: 1
            property real blurH: 1
            property string toastText: ""

            // Detected QR codes inside current selection: [{ data, x, y, w, h }]
            property var qrHits: []

            // Live Text OCR state: [{ text, x, y, w, h, line }]
            property var ocrBlocks: []
            property string ocrFullText: ""
            property bool ocrBusy: false
            readonly property string ocrEngine: Config.get("capture.ocr_engine", "rapidocr")
            onOcrEngineChanged: if (ocrBlocks.length > 0) { ocrBlocks = []; runOcr() }
            property bool ocrMenuOpen: false
            property int ocrSelStart: -1
            property int ocrSelEnd: -1
            property bool ocrDragging: false

            // Inline text tool
            property bool editingText: false
            property real textX: 0
            property real textY: 0
            property int textIndex: -1             // the text being changed; -1 = a new one
            property string textColor: strokeColor
            property int textSize: 30

            // Pending export trigger
            property string pendingAction: ""      // "save", "copy" or "search"
            property string pendingOutPath: ""

            readonly property var swatches: ["#e2342a", "#c9a25e", "#4ade80", "#60a5fa", "#f5f1ea", "#151517"]   // data: the pen colours
            readonly property var widths: [2, 4, 8]
            readonly property var tools: [
                { id: "select", name: I18n.trc("shot tool", "Frame and editing"), hint: I18n.tr("Right click: new area · Delete: remove the mark"), key: "0" },
                { id: "arrow", name: I18n.trc("shot tool", "Arrow"), hint: I18n.tr("Ctrl: draw over a mark"), key: "1" },
                { id: "line", name: I18n.trc("shot tool", "Line"), hint: I18n.tr("Ctrl: draw over a mark"), key: "2" },
                { id: "rect", name: I18n.trc("shot tool", "Rectangle"), hint: I18n.tr("Ctrl: draw over a mark"), key: "3" },
                { id: "pen", name: I18n.trc("shot tool", "Pen"), hint: I18n.tr("Right click: new area"), key: "4" },
                { id: "highlight", name: I18n.trc("shot tool", "Highlighter"), hint: I18n.tr("Right click: new area"), key: "5" },
                { id: "blur", name: I18n.trc("shot tool", "Blur"), hint: I18n.tr("Ctrl: draw over a mark"), key: "6" },
                { id: "text", name: I18n.trc("shot tool", "Text"), hint: I18n.tr("Double click: change the text"), key: "7" }
            ]

            Timer {
                id: toastTimer
                interval: 2200
                onTriggered: win.toastText = ""
            }

            function showToast(msg) {
                toastText = msg
                toastTimer.restart()
            }

            // QR scanner process (runs kvarts-shot qr on the selected region)
            Process {
                id: qrProc
                stdout: StdioCollector {
                    onStreamFinished: {
                        try {
                            const outer = JSON.parse(text)
                            const raw = (outer && Array.isArray(outer.data) && outer.data.length > 0) ? outer.data[0] : "[]"
                            const hits = JSON.parse(raw)
                            win.qrHits = Array.isArray(hits) ? hits : []
                        } catch (e) {
                            win.qrHits = []
                        }
                    }
                }
            }

            function triggerQrScan() {
                qrHits = []
                if (!hasSelection || selW < 24 || selH < 24 || root.freezePath === "") return
                const gx = Math.round(win.screen.x + selX)
                const gy = Math.round(win.screen.y + selY)
                const gw = Math.round(selW)
                const gh = Math.round(selH)
                qrProc.running = false
                qrProc.command = ["kvarts-shot", "qr", root.freezePath, String(gx), String(gy), String(gw), String(gh)]
                qrProc.running = true
            }

            function activateQr(data) {
                Quickshell.execDetached(["kvarts-shot", "copy-text", data])
                showToast(I18n.tr("QR code copied ✓"))
            }

            Process {
                id: ocrProc
                stdout: StdioCollector {
                    onStreamFinished: {
                        win.ocrBusy = false
                        try {
                            const outer = JSON.parse(text)
                            const raw = (outer && Array.isArray(outer.data) && outer.data.length > 0) ? outer.data[0] : "{}"
                            const res = JSON.parse(raw)
                            if (res.error && res.error !== "") {
                                win.ocrBlocks = []
                                win.ocrFullText = ""
                                win.showToast(res.error)
                            } else {
                                win.ocrBlocks = Array.isArray(res.blocks) ? res.blocks : []
                                win.ocrFullText = res.text || ""
                                if (win.ocrBlocks.length === 0) {
                                    win.showToast(I18n.tr("No text found"))
                                } else {
                                    win.showToast(I18n.tr("Select text with the mouse · Ctrl+C"))
                                }
                            }
                        } catch (e) {
                            win.ocrBlocks = []
                            win.ocrFullText = ""
                            win.showToast(I18n.tr("Text recognition failed"))
                        }
                    }
                }
            }

            function clearOcr() {
                ocrBlocks = []
                ocrFullText = ""
                ocrSelStart = -1
                ocrSelEnd = -1
                ocrDragging = false
            }

            function ocrWordAt(lx, ly) {
                if (ocrBlocks.length === 0) return -1
                const rx = lx - selX
                const ry = ly - selY
                let best = -1
                let bestDist = 1e9
                for (let i = 0; i < ocrBlocks.length; i++) {
                    const b = ocrBlocks[i]
                    if (rx >= b.x - 4 && rx <= b.x + b.w + 4 && ry >= b.y - 4 && ry <= b.y + b.h + 4) {
                        return i
                    }
                    const cx = b.x + b.w * 0.5
                    const cy = b.y + b.h * 0.5
                    const dy = (ry - cy) * 3.0
                    const dx = rx - cx
                    const d = dx * dx + dy * dy
                    if (d < bestDist) {
                        bestDist = d
                        best = i
                    }
                }
                return bestDist < 120 * 120 ? best : -1
            }

            function ocrSelectedText() {
                if (ocrBlocks.length === 0 || ocrSelStart < 0 || ocrSelEnd < 0) return ""
                const a = Math.min(ocrSelStart, ocrSelEnd)
                const b = Math.max(ocrSelStart, ocrSelEnd)
                let out = ""
                for (let i = a; i <= b && i < ocrBlocks.length; i++) {
                    if (i > a) {
                        out += (ocrBlocks[i - 1].line === ocrBlocks[i].line) ? " " : "\n"
                    }
                    out += ocrBlocks[i].text
                }
                return out
            }

            function runOcr() {
                if (!hasSelection || selW < 16 || selH < 16 || root.freezePath === "") return
                if (ocrBlocks.length > 0 && !ocrBusy) {
                    clearOcr()
                    return
                }
                ocrBusy = true
                clearOcr()
                const gx = Math.round(win.screen.x + selX)
                const gy = Math.round(win.screen.y + selY)
                const gw = Math.round(selW)
                const gh = Math.round(selH)
                ocrProc.running = false
                ocrProc.command = ["kvarts-shot", "ocr", root.freezePath, String(gx), String(gy), String(gw), String(gh), ocrEngine]
                ocrProc.running = true
            }

            function copyOcrText(str, msg) {
                if (!str || str === "") return
                Quickshell.execDetached(["kvarts-shot", "copy-text", str])
                showToast(msg)
            }

            function select(x, y, w, h) {
                root.activeScreen = win.screen.name
                root.mode = "region"
                aiming = false
                before = null
                selX = x; selY = y; selW = w; selH = h
                hasSelection = true
                selecting = false
                clearOcr()
                triggerQrScan()
            }
            function selectFullScreen() { select(0, 0, win.screen.width, win.screen.height) }

            // the visible part of the topmost window there
            function windowAt(lx, ly) {
                const gx = win.screen.x + lx, gy = win.screen.y + ly
                const w = ScreenPickerHost.editWindows.find(w => gx >= w.x && gx < w.x + w.w && gy >= w.y && gy < w.y + w.h)
                if (!w) return null
                const x = Math.max(0, w.x - win.screen.x), y = Math.max(0, w.y - win.screen.y)
                return { x: x, y: y, w: Math.min(win.screen.width, w.x + w.w - win.screen.x) - x, h: Math.min(win.screen.height, w.y + w.h - win.screen.y) - y }
            }
            function aim(lx, ly) {
                const w = windowAt(lx, ly)
                aiming = w !== null
                if (w) { selX = w.x; selY = w.y; selW = w.w; selH = w.h }
            }
            function pickWindow() {
                if (ScreenPickerHost.editWindows.length === 0) { showToast(I18n.tr("No windows on the screen")); return }
                before = hasSelection ? { x: selX, y: selY, w: selW, h: selH } : null
                picked = -1
                clearOcr()
                qrHits = []
                hasSelection = false
                root.mode = "window"
            }
            Component.onCompleted: {
                if (root.mode === "picture") {
                    const p = ScreenPickerHost.editWindows[0], x = p.x - win.screen.x, y = p.y - win.screen.y
                    if (x >= 0 && y >= 0 && x < win.screen.width && y < win.screen.height) select(x, y, p.w, p.h)
                    return
                }
                if (root.mode !== "screen") return
                const here = Windows.pointerOutput || Quickshell.screens[0].name
                if (win.screen.name === here) selectFullScreen()
            }

            function change(next) {
                past = past.concat([items])
                redoStack = []
                items = next
                annotCanvas.requestPaint()
            }
            function replaced(i, it) { const n = items.slice(); n[i] = it; return n }
            function removePicked() {
                if (picked < 0) return
                const i = picked
                picked = -1
                change(items.filter((x, k) => k !== i))
            }

            // Items the current tool may take at that place: the topmost, or -1
            function itemAt(mx, my) {
                if (tool === "pen" || tool === "highlight") return -1
                for (let i = items.length - 1; i >= 0; i--) {
                    const it = items[i]
                    if (tool === "text" && it.tool !== "text") continue
                    const inside = it.tool === "blur" && (tool === "select" || tool === "blur")
                    if (Annot.hit(it, mx, my, inside)) return i
                }
                return -1
            }
            function dragGrabbed(mx, my) {
                const g = grab, dx = mx - g.x, dy = my - g.y
                if (!g.moved && Math.hypot(dx, dy) < 3) return
                let it = g.handle ? Annot.resized(g.it, g.handle, dx, dy) : Annot.moved(g.it, dx, dy)
                if (g.handle && it.tool === "text") it = measured(it)
                g.moved = true
                items = replaced(picked, it)
                annotCanvas.requestPaint()
            }

            // Colour and width: of the item that was picked (or the text being typed), and of the next ones
            readonly property string styleColor: editingText ? textColor : (pickedItem && !pickedFresh && pickedItem.color) || strokeColor
            readonly property int styleWidth: pickedItem && !pickedFresh ? pickedItem.width : strokeWidth
            function setColor(c) {
                strokeColor = c; toolChosen = true
                if (editingText) textColor = c
                else if (pickedItem && !pickedFresh && pickedItem.tool !== "blur") change(replaced(picked, Object.assign({}, pickedItem, { color: c })))
            }
            function setWidth(w) {
                strokeWidth = w; toolChosen = true
                if (editingText) { textSize = w * 4 + 14; return }
                if (!pickedItem || pickedFresh || pickedItem.tool === "blur") return
                const it = Object.assign({}, pickedItem, { width: w })
                if (it.tool === "text") it.size = w * 4 + 14
                change(replaced(picked, it.tool === "text" ? measured(it) : it))
            }

            // the same font while typing and in the picture
            FontMetrics { id: textMetrics; font.family: Theme.fontUi; font.weight: Font.DemiBold }
            function measured(it) {
                textMetrics.font.pixelSize = it.size
                return Object.assign({}, it, { w: Math.ceil(textMetrics.advanceWidth(it.text)), h: Math.ceil(textMetrics.height) })
            }
            function editText(i, x, y) {
                const it = i >= 0 ? items[i] : null
                textX = it ? it.x : x
                textY = it ? it.y : y
                textColor = it ? it.color : strokeColor
                textSize = it ? it.size : strokeWidth * 4 + 14
                textInput.text = it ? it.text : ""
                picked = -1
                textIndex = i
                editingText = true
                textInput.forceActiveFocus()
                textInput.cursorPosition = textInput.text.length
                annotCanvas.requestPaint()
            }
            function endText() {
                editingText = false
                textIndex = -1
                textInput.text = ""
                textInput.focus = false   // else the scope hands the focus back to it, and the keys of the tools are lost
                keyScope.forceActiveFocus()
                annotCanvas.requestPaint()
            }
            function commitText() {
                if (!editingText) return
                const t = textInput.text.trim(), i = textIndex, old = i >= 0 ? items[i] : null
                // a new text stays where it was typed, also when the edge of the screen had pushed the box aside
                const it = measured({ tool: "text", x: old ? old.x : textBox.x + 6, y: old ? old.y : textBox.y + 6, text: t,
                                      color: textColor, size: textSize, width: old && old.size === textSize ? old.width : strokeWidth })
                endText()
                if (old) {
                    if (t === "") change(items.filter((x, k) => k !== i))
                    else if (t !== old.text || it.color !== old.color || it.size !== old.size) change(replaced(i, it))
                } else if (t !== "") change(items.concat([it]))
            }

            function undo() {
                if (past.length === 0) return
                picked = -1
                redoStack = redoStack.concat([items])
                items = past[past.length - 1]
                past = past.slice(0, -1)
                annotCanvas.requestPaint()
            }

            function redo() {
                if (redoStack.length === 0) return
                picked = -1
                past = past.concat([items])
                items = redoStack[redoStack.length - 1]
                redoStack = redoStack.slice(0, -1)
                annotCanvas.requestPaint()
            }

            function drawItem(ctx, it, ox, oy) {
                if (!it) return
                ctx.save()
                if (it.tool === "blur") {
                    const rx = Math.max(0, Math.floor(Math.min(it.x1, it.x2)))
                    const ry = Math.max(0, Math.floor(Math.min(it.y1, it.y2)))
                    const rw = Math.floor(Math.abs(it.x2 - it.x1))
                    const rh = Math.floor(Math.abs(it.y2 - it.y1))
                    if (rw > 2 && rh > 2 && win.blurLoaded && win.freezeW > 0 && win.freezeH > 0) {
                        const sx = (rx + win.screen.x) * (win.blurW / win.freezeW)
                        const sy = (ry + win.screen.y) * (win.blurH / win.freezeH)
                        const sw = Math.max(1, rw * (win.blurW / win.freezeW))
                        const sh = Math.max(1, rh * (win.blurH / win.freezeH))
                        ctx.imageSmoothingEnabled = false
                        ctx.drawImage(root.blurUrl, sx, sy, sw, sh, rx - ox, ry - oy, rw, rh)
                    }
                } else if (it.tool === "line") {
                    ctx.strokeStyle = it.color
                    ctx.lineWidth = it.width
                    ctx.lineCap = "round"
                    ctx.beginPath()
                    ctx.moveTo(it.x1 - ox, it.y1 - oy)
                    ctx.lineTo(it.x2 - ox, it.y2 - oy)
                    ctx.stroke()
                } else if (it.tool === "arrow") {
                    ctx.strokeStyle = it.color
                    ctx.fillStyle = it.color
                    ctx.lineWidth = it.width
                    ctx.lineCap = "round"
                    const x1 = it.x1 - ox, y1 = it.y1 - oy
                    const x2 = it.x2 - ox, y2 = it.y2 - oy
                    const angle = Math.atan2(y2 - y1, x2 - x1)
                    const head = Math.max(14, it.width * 4.2)
                    ctx.beginPath()
                    ctx.moveTo(x1, y1)
                    ctx.lineTo(x2 - Math.cos(angle) * head * 0.6, y2 - Math.sin(angle) * head * 0.6)
                    ctx.stroke()
                    ctx.beginPath()
                    ctx.moveTo(x2, y2)
                    ctx.lineTo(x2 - head * Math.cos(angle - Math.PI / 6), y2 - head * Math.sin(angle - Math.PI / 6))
                    ctx.lineTo(x2 - head * Math.cos(angle + Math.PI / 6), y2 - head * Math.sin(angle + Math.PI / 6))
                    ctx.closePath()
                    ctx.fill()
                } else if (it.tool === "rect") {
                    ctx.strokeStyle = it.color
                    ctx.lineWidth = it.width
                    ctx.strokeRect(
                        Math.min(it.x1, it.x2) - ox,
                        Math.min(it.y1, it.y2) - oy,
                        Math.abs(it.x2 - it.x1),
                        Math.abs(it.y2 - it.y1)
                    )
                } else if (it.tool === "pen" || it.tool === "highlight") {
                    const pts = it.pts || []
                    if (pts.length > 1) {
                        ctx.strokeStyle = it.color
                        ctx.globalAlpha = it.tool === "highlight" ? 0.36 : 1.0
                        ctx.lineWidth = it.tool === "highlight" ? it.width * 4 : it.width
                        ctx.lineCap = "round"
                        ctx.lineJoin = "round"
                        ctx.beginPath()
                        ctx.moveTo(pts[0].x - ox, pts[0].y - oy)
                        for (let i = 1; i < pts.length; i++) {
                            ctx.lineTo(pts[i].x - ox, pts[i].y - oy)
                        }
                        ctx.stroke()
                    }
                } else if (it.tool === "text") {
                    ctx.font = "600 " + it.size + "px \"" + Theme.fontUi + "\""
                    ctx.textBaseline = "top"
                    ctx.fillStyle = "rgba(0,0,0,0.65)"
                    ctx.fillText(it.text, it.x - ox + 1.5, it.y - oy + 1.5)
                    ctx.fillStyle = it.color
                    ctx.fillText(it.text, it.x - ox, it.y - oy)
                }
                ctx.restore()
            }

            function search() {
                if (Config.get("capture.search_ok", false)) exportSelection("search")
                else asking = "search"
            }
            function exportSelection(action) {
                if (!hasSelection || selW < 2 || selH < 2) return
                if (editingText) commitText()
                root.exportSeq += 1
                const rt = Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"
                pendingOutPath = rt + "/kvarts/shots/out-" + Date.now() + "-" + root.exportSeq + ".png"
                pendingAction = action
                exportCanvas.width = Math.max(1, Math.round(selW))
                exportCanvas.height = Math.max(1, Math.round(selH))
                exportCanvas.requestPaint()
            }

            // Export canvas (visible: true + opacity: 0 so QtQuick ALWAYS invokes onPaint!).
            // Never draws QR frames — only frozen image + user annotations.
            Canvas {
                id: exportCanvas
                visible: true
                opacity: 0
                enabled: false
                width: 1
                height: 1
                renderTarget: Canvas.Image
                Component.onCompleted: {
                    if (root.freezeUrl !== "") loadImage(root.freezeUrl)
                    if (root.blurUrl !== "") loadImage(root.blurUrl)
                }
                onPaint: {
                    if (win.pendingOutPath === "") return
                    const ctx = getContext("2d")
                    ctx.clearRect(0, 0, width, height)
                    const ox = Math.round(win.selX)
                    const oy = Math.round(win.selY)
                    if (win.imageLoaded) {
                        ctx.drawImage(root.freezeUrl, -win.screen.x - ox, -win.screen.y - oy)
                    }
                    for (let i = 0; i < win.items.length; i++) {
                        win.drawItem(ctx, win.items[i], ox, oy)
                    }
                    const outPath = win.pendingOutPath
                    const action = win.pendingAction
                    win.pendingOutPath = ""
                    save(outPath)
                    if (action === "search") {
                        Capture.searchImage(outPath)
                        root.closeAll()
                    } else {
                        root.keep({ win: win, action: action, path: outPath, items: win.items, x: win.selX, y: win.selY, w: win.selW, h: win.selH })
                    }
                }
            }

            FocusScope {
                id: keyScope
                anchors.fill: parent
                focus: true
                Component.onCompleted: forceActiveFocus()

                Keys.onEscapePressed: {
                    if (win.asking !== "") {
                        win.asking = ""
                    } else if (win.styleOpen) {
                        win.styleOpen = false
                    } else if (win.editingText) {
                        win.endText()
                    } else if (win.ocrMenuOpen) {
                        win.ocrMenuOpen = false
                    } else if (win.before) {
                        win.select(win.before.x, win.before.y, win.before.w, win.before.h)
                    } else if (win.pickedItem && !win.pickedFresh) {
                        win.picked = -1
                    } else {
                        root.askClose()
                    }
                }

                Keys.onPressed: event => {
                    if (win.editingText) return
                    // Tab walks the buttons
                    if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) return
                    if (win.asking !== "") { event.accepted = true; return }
                    if (event.key === Qt.Key_Escape) {
                        root.askClose()
                    } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Z) {
                        if (event.modifiers & Qt.ShiftModifier) win.redo()
                        else win.undo()
                    } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_C) {
                        const selTxt = win.ocrSelectedText()
                        if (selTxt !== "") win.copyOcrText(selTxt, I18n.tr("Text copied ✓"))
                        else win.exportSelection("copy")
                    } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_S) {
                        win.exportSelection("save")
                    } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_T) {
                        win.runOcr()
                    } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_G) {
                        win.search()
                    } else if (event.key === Qt.Key_Delete || event.key === Qt.Key_Backspace) {
                        win.removePicked()
                    } else if (event.key === Qt.Key_0) {
                        win.tool = "select"; win.toolChosen = true
                    } else if (event.key >= Qt.Key_1 && event.key <= Qt.Key_7) {
                        win.tool = win.tools[event.key - Qt.Key_1 + 1].id; win.toolChosen = true
                    }
                    // Swallow every key so nothing leaks to apps underneath
                    event.accepted = true
                }

                // 1. Frozen desktop background (instant 1:1 display)
                Image {
                    id: freezeImg
                    source: root.freezeUrl
                    cache: false
                    smooth: false
                    x: -win.screen.x
                    y: -win.screen.y
                    width: sourceSize.width
                    height: sourceSize.height
                    onStatusChanged: {
                        if (status === Image.Ready && sourceSize.width > 0) {
                            win.freezeW = sourceSize.width
                            win.freezeH = sourceSize.height
                        }
                    }
                }

                // Hidden probe for downscaled mosaic dimensions
                Image {
                    visible: false
                    source: root.blurUrl
                    cache: false
                    onStatusChanged: {
                        if (status === Image.Ready && sourceSize.width > 0) {
                            win.blurW = sourceSize.width
                            win.blurH = sourceSize.height
                            win.blurLoaded = true
                            annotCanvas.requestPaint()
                        }
                    }
                }

                // 2. Dimmed scrim outside the selection (leaves selected area 100% bright!)
                Rectangle {
                    visible: !win.hasSelection && !win.selecting && !win.aiming
                    anchors.fill: parent
                    color: "#5c000000"     // data: black over the taken picture, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection || win.selecting || win.aiming
                    x: 0; y: 0; width: parent.width; height: Math.max(0, win.selY)
                    color: "#66000000"     // data: black over the taken picture, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection || win.selecting || win.aiming
                    x: 0; y: win.selY + win.selH; width: parent.width; height: Math.max(0, parent.height - (win.selY + win.selH))
                    color: "#66000000"     // data: black over the taken picture, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection || win.selecting || win.aiming
                    x: 0; y: win.selY; width: Math.max(0, win.selX); height: Math.max(0, win.selH)
                    color: "#66000000"     // data: black over the taken picture, whatever the theme
                }
                Rectangle {
                    visible: win.hasSelection || win.selecting || win.aiming
                    x: win.selX + win.selW; y: win.selY; width: Math.max(0, parent.width - (win.selX + win.selW)); height: Math.max(0, win.selH)
                    color: "#66000000"     // data: black over the taken picture, whatever the theme
                }

                // 3. Visible canvas ABOVE scrim so annotations drawn on unselected territory are clearly visible!
                Canvas {
                    id: annotCanvas
                    anchors.fill: parent
                    renderTarget: Canvas.Image
                    Component.onCompleted: {
                        if (root.freezeUrl !== "") loadImage(root.freezeUrl)
                        if (root.blurUrl !== "") loadImage(root.blurUrl)
                    }
                    onImageLoaded: {
                        win.imageLoaded = true
                        requestPaint()
                    }
                    onPaint: {
                        const ctx = getContext("2d")
                        ctx.clearRect(0, 0, width, height)
                        for (let i = 0; i < win.items.length; i++) {
                            if (i !== win.textIndex) win.drawItem(ctx, win.items[i], 0, 0)
                        }
                        if (win.draft) {
                            win.drawItem(ctx, win.draft, 0, 0)
                        }
                    }
                }

                // 4. Fullscreen mouse interaction (LMB = draw / handles, RMB = change/redraw selection!)
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    // Worked out at every move, and kept while something is being dragged
                    function cursorOf(side) {
                        switch (side) {
                        case "nw": case "se": return Qt.SizeFDiagCursor
                        case "ne": case "sw": return Qt.SizeBDiagCursor
                        case "n": case "s": return Qt.SizeVerCursor
                        case "w": case "e": return Qt.SizeHorCursor
                        case "end": return Qt.PointingHandCursor
                        default: return Qt.SizeAllCursor
                        }
                    }
                    function cursorAt(mx, my, fresh) {
                        if (!win.hasSelection) return root.mode === "window" && !win.selecting ? Qt.PointingHandCursor : Qt.CrossCursor
                        if (win.whole) return Qt.CrossCursor
                        if (!fresh && win.pickedItem) {
                            const p = Annot.handleAt(win.pickedItem, mx, my)
                            if (p) return cursorOf(p.side)
                        }
                        const h = hitHandle(mx, my)
                        if (h !== "") return cursorOf(h)
                        if (!fresh && win.itemAt(mx, my) >= 0) return Qt.SizeAllCursor
                        if (win.tool === "text") return Qt.IBeamCursor
                        if (win.tool === "select" && inFrame(mx, my)) return Qt.SizeAllCursor
                        return Qt.CrossCursor
                    }
                    cursorShape: Qt.CrossCursor
                    function inFrame(mx, my) {
                        return mx >= win.selX && mx <= win.selX + win.selW && my >= win.selY && my <= win.selY + win.selH
                    }

                    function hitHandle(mx, my) {
                        if (!win.hasSelection) return ""
                        const pad = 10
                        const l = Math.abs(mx - win.selX) <= pad
                        const r = Math.abs(mx - (win.selX + win.selW)) <= pad
                        const t = Math.abs(my - win.selY) <= pad
                        const b = Math.abs(my - (win.selY + win.selH)) <= pad
                        const inX = mx >= win.selX - pad && mx <= win.selX + win.selW + pad
                        const inY = my >= win.selY - pad && my <= win.selY + win.selH + pad
                        if (t && l) return "nw"
                        if (t && r) return "ne"
                        if (b && l) return "sw"
                        if (b && r) return "se"
                        if (t && inX) return "n"
                        if (b && inX) return "s"
                        if (l && inY) return "w"
                        if (r && inY) return "e"
                        return ""
                    }

                    onPressed: mouse => {
                        if (win.editingText) {
                            win.commitText()
                            if (win.tool === "text" && mouse.button === Qt.LeftButton) return   // a click beside a text ends it
                        }
                        const fresh = !!(mouse.modifiers & Qt.ControlModifier)
                        const p = win.hasSelection && win.pickedItem && !fresh ? Annot.handleAt(win.pickedItem, mouse.x, mouse.y) : null

                        // RMB anywhere = change / redraw selection rectangle!
                        if (mouse.button === Qt.RightButton) {
                            root.activeScreen = win.screen.name
                            root.mode = "region"
                            win.aiming = false
                            win.before = null
                            win.picked = -1
                            cursorShape = Qt.CrossCursor
                            win.qrHits = []
                            win.ocrBlocks = []
                            win.ocrFullText = ""
                            win.hasSelection = false
                            win.selecting = true
                            win.dragStartX = mouse.x
                            win.dragStartY = mouse.y
                            win.selX = mouse.x
                            win.selY = mouse.y
                            win.selW = 0
                            win.selH = 0
                            return
                        }

                        // First LMB drag on screen: create selection rectangle
                        if (!win.hasSelection && root.mode === "window") {
                            win.aim(mouse.x, mouse.y)
                            if (win.aiming) win.select(win.selX, win.selY, win.selW, win.selH)
                            return
                        }
                        if (!win.hasSelection || win.whole) {
                            win.fromWhole = win.whole
                            win.styleOpen = false
                            win.ocrMenuOpen = false
                            win.hasSelection = false
                            root.activeScreen = win.screen.name
                            win.qrHits = []
                            win.ocrBlocks = []
                            win.ocrFullText = ""
                            win.selecting = true
                            win.dragStartX = mouse.x
                            win.dragStartY = mouse.y
                            win.selX = mouse.x
                            win.selY = mouse.y
                            win.selW = 0
                            win.selH = 0
                            return
                        }

                        win.styleOpen = false
                        win.ocrMenuOpen = false
                        cursorShape = cursorAt(mouse.x, mouse.y, fresh)

                        // A handle of the picked item
                        if (p) {
                            win.grab = { it: win.pickedItem, items: win.items, handle: p, x: mouse.x, y: mouse.y, moved: false }
                            return
                        }

                        // Resize handle check (works in ANY tool!)
                        const h = hitHandle(mouse.x, mouse.y)
                        if (h !== "") {
                            win.handleMode = h
                            win.dragStartX = mouse.x
                            win.dragStartY = mouse.y
                            win.origX = win.selX
                            win.origY = win.selY
                            win.origW = win.selW
                            win.origH = win.selH
                            return
                        }

                        // Something drawn: take it
                        const at = fresh ? -1 : win.itemAt(mouse.x, mouse.y)
                        win.picked = at
                        win.pickedFresh = false
                        if (at >= 0) {
                            win.grab = { it: win.items[at], items: win.items, handle: null, x: mouse.x, y: mouse.y, moved: false }
                            return
                        }

                        const inside = inFrame(mouse.x, mouse.y)

                        if (win.tool === "select") {
                            if (inside) {
                                win.handleMode = "move"
                                win.dragStartX = mouse.x
                                win.dragStartY = mouse.y
                                win.origX = win.selX
                                win.origY = win.selY
                            } else {
                                win.qrHits = []
                                win.ocrBlocks = []
                                win.ocrFullText = ""
                                win.hasSelection = false
                                win.selecting = true
                                win.dragStartX = mouse.x
                                win.dragStartY = mouse.y
                                win.selX = mouse.x
                                win.selY = mouse.y
                                win.selW = 0
                                win.selH = 0
                            }
                            return
                        }

                        // Drawing is allowed both inside AND outside the selected area
                        if (win.tool === "text") {
                            win.editText(-1, mouse.x, mouse.y)
                            return
                        }

                        if (win.tool === "pen" || win.tool === "highlight") {
                            win.draft = { tool: win.tool, color: win.strokeColor, width: win.strokeWidth, pts: [{ x: mouse.x, y: mouse.y }] }
                        } else {
                            win.draft = { tool: win.tool, color: win.strokeColor, width: win.strokeWidth, x1: mouse.x, y1: mouse.y, x2: mouse.x, y2: mouse.y }
                        }
                        annotCanvas.requestPaint()
                    }

                    onDoubleClicked: mouse => {
                        if (mouse.button !== Qt.LeftButton || !win.hasSelection || win.editingText) return
                        const i = win.itemAt(mouse.x, mouse.y)
                        win.grab = null
                        if (i >= 0 && win.items[i].tool === "text") win.editText(i, 0, 0)
                    }
                    onExited: if (!pressed) win.aiming = false

                    onPositionChanged: mouse => {
                        if (!pressed) {
                            if (root.mode === "window" && !win.hasSelection) win.aim(mouse.x, mouse.y)
                            cursorShape = cursorAt(mouse.x, mouse.y, !!(mouse.modifiers & Qt.ControlModifier))
                            return
                        }
                        if (win.grab) {
                            win.dragGrabbed(mouse.x, mouse.y)
                            if (win.grab.handle && win.pickedItem) cursorShape = cursorOf(Annot.sideNow(win.pickedItem, win.grab.handle))
                            return
                        }
                        if (win.selecting) {
                            win.selX = Math.min(win.dragStartX, mouse.x)
                            win.selY = Math.min(win.dragStartY, mouse.y)
                            win.selW = Math.abs(mouse.x - win.dragStartX)
                            win.selH = Math.abs(mouse.y - win.dragStartY)
                            return
                        }
                        if (win.handleMode !== "") {
                            const dx = mouse.x - win.dragStartX
                            const dy = mouse.y - win.dragStartY
                            if (win.handleMode === "move") {
                                win.selX = Math.max(0, Math.min(win.width - win.selW, win.origX + dx))
                                win.selY = Math.max(0, Math.min(win.height - win.selH, win.origY + dy))
                            } else {
                                let x1 = win.origX, y1 = win.origY
                                let x2 = win.origX + win.origW, y2 = win.origY + win.origH
                                if (win.handleMode.indexOf("w") >= 0) x1 = Math.max(0, Math.min(x2 - 16, win.origX + dx))
                                if (win.handleMode.indexOf("e") >= 0) x2 = Math.min(win.width, Math.max(x1 + 16, win.origX + win.origW + dx))
                                if (win.handleMode.indexOf("n") >= 0) y1 = Math.max(0, Math.min(y2 - 16, win.origY + dy))
                                if (win.handleMode.indexOf("s") >= 0) y2 = Math.min(win.height, Math.max(y1 + 16, win.origY + win.origH + dy))
                                win.selX = x1; win.selY = y1; win.selW = x2 - x1; win.selH = y2 - y1
                            }
                            return
                        }
                        if (win.draft) {
                            if (win.draft.tool === "pen" || win.draft.tool === "highlight") {
                                win.draft.pts.push({ x: mouse.x, y: mouse.y })
                            } else {
                                win.draft.x2 = mouse.x
                                win.draft.y2 = mouse.y
                            }
                            annotCanvas.requestPaint()
                        }
                    }

                    onCanceled: { if (win.selecting) { win.selecting = false; if (win.fromWhole) win.selectFullScreen(); win.fromWhole = false }
                        if (win.grab) win.items = win.grab.items; win.grab = null; win.draft = null; annotCanvas.requestPaint() }
                    onReleased: mouse => {
                        if (win.grab) {
                            const g = win.grab, i = win.picked
                            win.grab = null
                            if (g.moved) {
                                win.past = win.past.concat([g.items])
                                win.redoStack = []
                            } else if (win.tool === "text" && !g.handle) win.editText(i, 0, 0)
                            cursorShape = cursorAt(mouse.x, mouse.y, false)
                            return
                        }
                        if (win.selecting) {
                            win.selecting = false
                            if (win.selW >= 8 && win.selH >= 8) {
                                win.hasSelection = true
                                win.triggerQrScan()
                            } else if (win.fromWhole) {
                                win.selectFullScreen()
                            } else {
                                win.hasSelection = false
                            }
                            win.fromWhole = false
                            return
                        }
                        if (win.handleMode !== "") {
                            win.handleMode = ""
                            win.ocrBlocks = []
                            win.ocrFullText = ""
                            win.triggerQrScan()
                            return
                        }
                        if (win.draft) {
                            const it = win.draft
                            win.draft = null
                            // a click without a drag draws nothing
                            const b = Annot.bounds(it)
                            if (b.w < 3 && b.h < 3) { annotCanvas.requestPaint(); return }
                            win.change(win.items.concat([it]))
                            if (!Annot.isStroke(it)) { win.picked = win.items.length - 1; win.pickedFresh = true }
                            cursorShape = cursorAt(mouse.x, mouse.y, false)
                        }
                    }
                }

                // 4b. The picked item: its outline and handles (only on the screen, never in the picture)
                Item {
                    id: pickedBox
                    readonly property var it: win.pickedItem
                    readonly property var box: it ? Annot.bounds(it) : null
                    visible: it !== null && win.hasSelection
                    anchors.fill: parent
                    z: 20
                    Rectangle {     // own: an outline, not a plate
                        readonly property bool framed: !!pickedBox.it && (pickedBox.it.tool === "text" || Annot.isStroke(pickedBox.it) || pickedBox.it.tool === "blur")
                        visible: framed
                        x: pickedBox.box ? pickedBox.box.x : 0
                        y: pickedBox.box ? pickedBox.box.y : 0
                        width: pickedBox.box ? pickedBox.box.w : 0
                        height: pickedBox.box ? pickedBox.box.h : 0
                        color: "transparent"
                        border { width: 1; color: Theme.accent }
                    }
                    Repeater {
                        model: pickedBox.it ? Annot.handles(pickedBox.it).length : 0
                        delegate: Rectangle {
                            required property int index
                            readonly property var at: (pickedBox.it && Annot.handles(pickedBox.it)[index]) || { x: 0, y: 0 }
                            width: 10; height: 10; radius: 5
                            x: at.x - 5; y: at.y - 5
                            color: Theme.inkBright
                            border { width: 2; color: Theme.paper }
                        }
                    }
                }

                // 5. Selection border + 4 corner resize handles + dimensions badge
                Item {
                    visible: win.hasSelection || win.selecting || win.aiming
                    x: win.selX
                    y: win.selY
                    width: win.selW
                    height: win.selH

                    Rectangle {     // own: an outline, not a plate
                        anchors.fill: parent
                        color: "transparent"
                        border.color: Theme.accent
                        border.width: 2
                    }

                    Repeater {
                        model: win.hasSelection ? [
                            { ax: 0, ay: 0 },
                            { ax: 1, ay: 0 },
                            { ax: 0, ay: 1 },
                            { ax: 1, ay: 1 }
                        ] : []
                        delegate: Rectangle {
                            required property var modelData
                            width: 10; height: 10; radius: 5
                            color: Theme.inkBright
                            border.color: Theme.accent
                            border.width: 2
                            x: modelData.ax * parent.width - 5
                            y: modelData.ay * parent.height - 5
                        }
                    }

                    Surface {
                        x: 0
                        y: win.selY > 34 ? -30 : 8
                        radius: Theme.rCtl
                        color: Theme.well
                        border.color: Theme.line
                        border.width: Theme.border
                        width: dimLbl.implicitWidth + 16
                        height: 24
                        Text {
                            id: dimLbl
                            anchors.centerIn: parent
                            text: Math.round(win.selW) + " × " + Math.round(win.selH)
                            color: Theme.dim
                            font.family: Theme.fontMono
                            font.pixelSize: Theme.fMicro + 1
                            font.letterSpacing: 0.6
                        }
                    }
                }

                // 5b. Detected QR code clickable overlay frames (Ryoku gold accent; NEVER saved in PNG!)
                Repeater {
                    model: win.hasSelection ? win.qrHits : []
                    delegate: Item {
                        required property var modelData
                        x: win.selX + modelData.x - 4
                        y: win.selY + modelData.y - 4
                        width: modelData.w + 8
                        height: modelData.h + 8
                        z: 22

                        Surface {
                            anchors.fill: parent
                            radius: Theme.rCtl
                            color: Qt.rgba(Theme.gold.r, Theme.gold.g, Theme.gold.b, (qrArea.containsMouse ? 40 : 20) / 255)
                            border.color: Theme.gold
                            border.width: 1.5
                            Behavior on color { ColorAnimation { duration: Anim.fast } }
                        }

                        Surface {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: parent.height + 6
                            height: Theme.ctlH
                            width: Math.min(300, qrRow.implicitWidth + 18)
                            radius: Theme.radius
                            color: qrArea.containsMouse ? Theme.raised : Theme.paper
                            Glide { on: qrArea.containsMouse }
                            border.color: Theme.gold
                            border.width: Theme.border
                            Behavior on color { ColorAnimation { duration: Anim.fast } }

                            Row {
                                id: qrRow
                                anchors.centerIn: parent
                                spacing: 8
                                Rectangle {     // own: the sign of a code
                                    width: qrTag.implicitWidth + 8
                                    height: 16
                                    radius: Theme.rToggle
                                    color: Theme.gold
                                    anchors.verticalCenter: parent.verticalCenter
                                    Text {
                                        id: qrTag
                                        anchors.centerIn: parent
                                        text: "QR"
                                        color: Theme.well
                                        font.family: Theme.fontMono
                                        font.pixelSize: Theme.fMicro
                                        font.weight: Font.Bold
                                    }
                                }
                                Text {
                                    width: Math.min(230, implicitWidth)
                                    elide: Text.ElideRight
                                    text: modelData.data
                                    color: Theme.inkBright
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.fLabel
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                            }
                        }

                        MouseArea {
                            id: qrArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: win.activateQr(modelData.data)
                        }
                    }
                }

                // 5c. Live Text OCR drag-to-select overlay (word-level highlight, NEVER saved in PNG!)
                Item {
                    visible: win.hasSelection && win.ocrBlocks.length > 0
                    x: win.selX
                    y: win.selY
                    width: win.selW
                    height: win.selH
                    z: 21

                    Repeater {
                        model: win.ocrBlocks
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            readonly property bool selected: win.ocrSelStart >= 0 && win.ocrSelEnd >= 0 &&
                                index >= Math.min(win.ocrSelStart, win.ocrSelEnd) &&
                                index <= Math.max(win.ocrSelStart, win.ocrSelEnd)
                            x: modelData.x - 1
                            y: modelData.y - 1
                            width: modelData.w + 2
                            height: modelData.h + 2
                            radius: 2
                            color: selected ? Qt.rgba(Theme.gold.r, Theme.gold.g, Theme.gold.b, 96 / 255) : "#14f5f1ea"   // data: a warm white wash over words of the picture
                            border.color: selected ? Theme.gold : "transparent"
                            border.width: selected ? 1 : 0
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton
                        cursorShape: Qt.IBeamCursor
                        onPressed: mouse => {
                            keyScope.forceActiveFocus()
                            const idx = win.ocrWordAt(win.selX + mouse.x, win.selY + mouse.y)
                            win.ocrSelStart = idx
                            win.ocrSelEnd = idx
                            win.ocrDragging = idx >= 0
                        }
                        onPositionChanged: mouse => {
                            if (!win.ocrDragging) return
                            const idx = win.ocrWordAt(win.selX + mouse.x, win.selY + mouse.y)
                            if (idx >= 0) win.ocrSelEnd = idx
                        }
                        onReleased: {
                            win.ocrDragging = false
                        }
                        onDoubleClicked: mouse => {
                            const idx = win.ocrWordAt(win.selX + mouse.x, win.selY + mouse.y)
                            if (idx < 0) return
                            const targetLine = win.ocrBlocks[idx].line
                            let a = idx, b = idx
                            while (a > 0 && win.ocrBlocks[a - 1].line === targetLine) a--
                            while (b + 1 < win.ocrBlocks.length && win.ocrBlocks[b + 1].line === targetLine) b++
                            win.ocrSelStart = a
                            win.ocrSelEnd = b
                        }
                    }
                }

                // 6. Inline text box directly on the frozen screen
                Surface {
                    id: textBox
                    visible: win.editingText
                    x: Math.min(win.width - width - 8, Math.max(8, win.textX - 6))
                    y: Math.min(win.height - height - 8, Math.max(8, win.textY - 6))
                    width: Math.max(180, textInput.implicitWidth + 20)
                    height: textInput.implicitHeight + 12
                    radius: Theme.radius * Style.field.radius
                    color: Style.field.focus.fill
                    border.color: Style.field.focus.line
                    z: 30

                    TextInput {
                        id: textInput
                        anchors.fill: parent
                        anchors.margins: 6
                        color: win.textColor
                        font.family: Theme.fontUi
                        font.pixelSize: win.textSize
                        font.weight: Font.DemiBold
                        selectByMouse: true
                        Keys.onReturnPressed: win.commitText()
                        Keys.onEnterPressed: win.commitText()
                        Keys.onEscapePressed: win.endText()
                    }
                }

                // 7. Initial top hint bar (Ryoku flat surface)
                Surface {
                    material: "menu"
                    visible: !win.hasSelection && !win.selecting && (root.activeScreen === "" || win.isActive)
                    anchors.top: parent.top
                    anchors.topMargin: 24
                    anchors.horizontalCenter: parent.horizontalCenter
                    z: 20
                    radius: Theme.rCtl
                    width: initRow.implicitWidth + 24
                    height: 48

                    Row {
                        id: initRow
                        anchors.centerIn: parent
                        spacing: 12

                        Segmented {
                            width: 330
                            anchors.verticalCenter: parent.verticalCenter
                            options: [{ id: "region", text: I18n.trc("screen pick", "Region") }, { id: "window", text: I18n.trc("screen pick", "Window") }, { id: "screen", text: I18n.trc("screen pick", "Whole screen") }]
                            current: root.mode
                            onPicked: id => {
                                if (id === "screen") win.selectFullScreen()
                                else if (id === "window") win.pickWindow()
                                else { root.mode = "region"; win.aiming = false; win.before = null }
                            }
                        }

                        Surface {
                            height: Theme.ctlH; width: escLbl.implicitWidth + 14; radius: Theme.radius * Style.button.radius; border.width: 0
                            color: escArea.containsMouse ? Style.quiet.hover.fill : Style.quiet.fill
                            Glide { on: escArea.containsMouse }
                            Behavior on color { ColorAnimation { duration: Anim.fast } }
                            anchors.verticalCenter: parent.verticalCenter
                            Text { id: escLbl; anchors.centerIn: parent; text: "ESC"; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                            Press { down: escArea.pressed }
                            MouseArea { id: escArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.askClose() }
                        }
                    }
                }

                // 8. Modern single-row Ryoku architectural HUD (3 clean Surface islands + toast + style popover)
                Item {
                    id: hud
                    visible: win.hasSelection && win.isActive
                    z: 25
                    width: hudRow.implicitWidth
                    height: 44
                    x: Math.max(12, Math.min(win.width - width - 12, win.selX + (win.selW - width) * 0.5))
                    y: {
                        const below = win.selY + win.selH + 14
                        if (below + height <= win.height - 14) return below
                        const above = win.selY - height - 14
                        if (above >= 64) return above
                        return win.height - height - 18
                    }

                    // Toast pill directly above the HUD
                    Surface {
                        visible: win.toastText !== ""
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.top
                        anchors.bottomMargin: 8
                        height: 24
                        width: tipLbl.implicitWidth + 18
                        radius: Theme.rCtl
                        color: Theme.gold
                        border.color: Theme.gold
                        border.width: Theme.border
                        Text {
                            id: tipLbl
                            anchors.centerIn: parent
                            text: win.toastText
                            color: Theme.well
                            font.family: Theme.fontMono
                            font.pixelSize: Theme.fMicro + 1
                            font.weight: Font.Bold
                            font.letterSpacing: 1.0
                        }
                    }

                    // Expandable Style popover (colors + stroke width) above the style capsule
                    Surface {
                        material: "menu"
                        visible: win.styleOpen
                        anchors.bottom: parent.top
                        anchors.bottomMargin: 8
                        x: toolsIsland.width + 8
                        height: 40
                        width: stylePopRow.implicitWidth + 24
                        radius: Theme.rCtl
                        z: 28

                        Row {
                            id: stylePopRow
                            anchors.centerIn: parent
                            spacing: 10

                            Row {
                                spacing: 6
                                anchors.verticalCenter: parent.verticalCenter
                                Repeater {
                                    model: win.swatches
                                    delegate: TextButton {
                                        required property string modelData
                                        readonly property bool active: win.styleColor === modelData
                                        width: 22; height: 22; radius: 11; quiet: true; color: "transparent"
                                        border.color: active ? Theme.inkBright : "transparent"
                                        border.width: 1.5
                                        tip: modelData
                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: 14; height: 14; radius: 7
                                            color: modelData
                                            border.color: Theme.line
                                            border.width: 1
                                        }
                                        onClicked: { win.setColor(modelData); win.styleOpen = false }
                                    }
                                }
                            }

                            Rectangle { width: 1; height: 18; color: Theme.line; anchors.verticalCenter: parent.verticalCenter }

                            Row {
                                spacing: 4
                                anchors.verticalCenter: parent.verticalCenter
                                Repeater {
                                    model: win.widths
                                    delegate: TextButton {
                                        required property int modelData
                                        readonly property bool active: win.styleWidth === modelData
                                        width: 26; height: 26; quiet: true; chosen: active
                                        tip: I18n.tr("%1 px").arg(modelData)
                                        Rectangle {     // own: a dot of the width it sets
                                            anchors.centerIn: parent
                                            width: modelData + 3; height: modelData + 3; radius: (modelData + 3) / 2
                                            color: active ? Theme.inkBright : Theme.dim
                                        }
                                        onClicked: { win.setWidth(modelData); win.styleOpen = false }
                                    }
                                }
                            }
                        }
                    }

                    // The engines of the OCR button (its right click). Not a PopupMenu: a popup lies under this overlay window
                    Surface {
                        material: "menu"
                        visible: win.ocrMenuOpen
                        anchors.bottom: parent.top
                        anchors.bottomMargin: 8
                        x: win.ocrMenuOpen ? Math.min(ocrBtn.mapToItem(hud, 0, 0).x, hud.width - width) : 0
                        width: 250
                        height: ocrMenuCol.implicitHeight + 12
                        z: 28
                        MouseArea { anchors.fill: parent }

                        Column {
                            id: ocrMenuCol
                            x: 6; y: 6
                            width: parent.width - 12
                            spacing: 2
                            Repeater {
                                model: [
                                    { id: "rapidocr", name: "RapidOCR", sub: I18n.tr("Neural network: more accurate") },
                                    { id: "tesseract", name: "Tesseract", sub: I18n.tr("Classic engine") }
                                ]
                                delegate: MenuRow {
                                    required property var modelData
                                    text: modelData.name
                                    sub: modelData.sub
                                    current: win.ocrEngine === modelData.id
                                    onClicked: { win.ocrMenuOpen = false; Config.set("capture.ocr_engine", modelData.id) }
                                }
                            }
                        }
                    }

                    Row {
                        id: hudRow
                        spacing: 8

                        // Island 1: Architectural numbered tool tiles, each with its key
                        Surface {
                            material: "menu"
                            id: toolsIsland
                            height: 44
                            width: tilesRow.implicitWidth + 8
                            radius: Theme.rCtl

                            Row {
                                id: tilesRow
                                anchors.centerIn: parent
                                spacing: 2

                                // What is taken: a window or the whole screen instead of the area
                                Repeater {
                                    model: [{ id: "window", icon: "window", tip: I18n.tr("Pick a window") }, { id: "screen", icon: "video-display", tip: I18n.trc("screen pick", "Whole screen") }]
                                    delegate: GlyphButton {
                                        required property var modelData
                                        width: 34; height: 36; quiet: true
                                        icon: modelData.icon; tip: modelData.tip
                                        onClicked: {
                                            if (win.editingText) win.commitText()
                                            win.styleOpen = false
                                            win.ocrMenuOpen = false
                                            if (modelData.id === "screen") win.selectFullScreen()
                                            else win.pickWindow()
                                        }
                                    }
                                }
                                Rectangle { width: 1; height: 18; color: Theme.line; anchors.verticalCenter: parent.verticalCenter }

                                Repeater {
                                    model: win.tools
                                    delegate: TextButton {
                                        id: tile
                                        required property var modelData
                                        readonly property bool active: win.tool === modelData.id && !win.whole
                                        readonly property color fg: active ? Theme.inkBright : Theme.ink
                                        width: 38
                                        height: 36
                                        quiet: true; chosen: active
                                        tip: modelData.name + " · " + modelData.hint
                                        shortcut: modelData.key

                                        // Signature Ryoku micro index: the key of the tool
                                        Text {
                                            x: 4; y: 2
                                            text: tile.modelData.key
                                            color: tile.fg
                                            opacity: tile.active ? 0.55 : 0.32
                                            font.family: Theme.fontMono
                                            font.pixelSize: 8
                                        }

                                        // Crisp 1.5px vector icon
                                        Canvas {
                                            width: 16
                                            height: 16
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            y: 13
                                            property color fg: tile.fg
                                            property string kind: tile.modelData.id
                                            onFgChanged: requestPaint()
                                            onPaint: {
                                                const ctx = getContext("2d")
                                                ctx.clearRect(0, 0, width, height)
                                                ctx.strokeStyle = fg
                                                ctx.fillStyle = fg
                                                ctx.lineWidth = 1.5
                                                ctx.lineCap = "round"
                                                ctx.lineJoin = "round"
                                                if (kind === "select") {
                                                    ctx.beginPath()
                                                    ctx.moveTo(2, 6); ctx.lineTo(2, 2); ctx.lineTo(6, 2)
                                                    ctx.moveTo(10, 2); ctx.lineTo(14, 2); ctx.lineTo(14, 6)
                                                    ctx.moveTo(14, 10); ctx.lineTo(14, 14); ctx.lineTo(10, 14)
                                                    ctx.moveTo(6, 14); ctx.lineTo(2, 14); ctx.lineTo(2, 10)
                                                    ctx.stroke()
                                                } else if (kind === "arrow") {
                                                    ctx.beginPath()
                                                    ctx.moveTo(2, 14); ctx.lineTo(14, 2)
                                                    ctx.moveTo(7, 2); ctx.lineTo(14, 2); ctx.lineTo(14, 9)
                                                    ctx.stroke()
                                                } else if (kind === "line") {
                                                    ctx.beginPath()
                                                    ctx.moveTo(2, 14); ctx.lineTo(14, 2)
                                                    ctx.stroke()
                                                } else if (kind === "rect") {
                                                    ctx.strokeRect(2, 3, 12, 10)
                                                } else if (kind === "pen") {
                                                    ctx.beginPath()
                                                    ctx.moveTo(2, 13); ctx.bezierCurveTo(6, 3, 10, 13, 14, 3)
                                                    ctx.stroke()
                                                } else if (kind === "highlight") {
                                                    ctx.lineWidth = 4.5
                                                    ctx.globalAlpha = 0.55
                                                    ctx.beginPath()
                                                    ctx.moveTo(2, 12); ctx.lineTo(14, 4)
                                                    ctx.stroke()
                                                } else if (kind === "blur") {
                                                    const sz = 4.5
                                                    for (let r = 0; r < 3; r++) {
                                                        for (let c = 0; c < 3; c++) {
                                                            ctx.globalAlpha = ((r + c) % 2 === 0) ? 0.92 : 0.28
                                                            ctx.fillRect(1 + c * sz, 1 + r * sz, sz - 0.6, sz - 0.6)
                                                        }
                                                    }
                                                } else if (kind === "text") {
                                                    ctx.beginPath()
                                                    ctx.moveTo(3, 3); ctx.lineTo(13, 3)
                                                    ctx.moveTo(8, 3); ctx.lineTo(8, 13)
                                                    ctx.moveTo(5, 13); ctx.lineTo(11, 13)
                                                    ctx.stroke()
                                                }
                                            }
                                        }

                                        onClicked: {
                                            if (win.editingText) win.commitText()
                                            win.styleOpen = false
                                            win.ocrMenuOpen = false
                                            win.tool = modelData.id
                                            win.toolChosen = true
                                        }
                                    }
                                }
                            }
                        }

                        // Island 2: Color/Width trigger + Undo/Redo
                        Surface {
                            material: "menu"
                            height: 44
                            width: styleIslandRow.implicitWidth + 12
                            radius: Theme.rCtl

                            Row {
                                id: styleIslandRow
                                anchors.centerIn: parent
                                spacing: 4

                                TextButton {
                                    height: 32; width: styleBtnRow.implicitWidth + 14
                                    quiet: true; chosen: win.styleOpen
                                    tip: I18n.tr("Colour and width")
                                    Row {
                                        id: styleBtnRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        Rectangle {
                                            width: 14; height: 14; radius: 7
                                            color: win.styleColor
                                            border.color: Theme.inkBright
                                            border.width: 1
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                        Text {
                                            text: win.pickedItem && !win.pickedFresh && !win.styleWidth ? win.pickedItem.size + "PX" : win.styleWidth + "PX"
                                            color: Theme.dim
                                            font.family: Theme.fontMono
                                            font.pixelSize: Theme.fMicro + 1
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                    onClicked: { win.ocrMenuOpen = false; win.styleOpen = !win.styleOpen }
                                }

                                Rectangle { width: 1; height: 18; color: Theme.line; anchors.verticalCenter: parent.verticalCenter }

                                GlyphButton {
                                    height: 32; width: 30; quiet: true
                                    icon: "edit-undo"; tip: I18n.tr("Undo"); shortcut: "Ctrl+Z"
                                    enabled: win.past.length > 0
                                    onClicked: win.undo()
                                }
                                GlyphButton {
                                    height: 32; width: 30; quiet: true
                                    icon: "edit-redo"; tip: I18n.trc("shot", "Redo"); shortcut: "Ctrl+Shift+Z"
                                    enabled: win.redoStack.length > 0
                                    onClicked: win.redo()
                                }
                            }
                        }

                        // Island 3: OCR + Copy + Save + Close
                        Surface {
                            material: "menu"
                            height: 44
                            width: actIslandRow.implicitWidth + 12
                            radius: Theme.rCtl

                            Row {
                                id: actIslandRow
                                anchors.centerIn: parent
                                spacing: 6

                                // OCR (right click: which engine reads the text)
                                TextButton {
                                    id: ocrBtn
                                    height: 30; width: 34
                                    on: win.ocrBlocks.length > 0
                                    color: on ? Theme.gold : (lit || win.ocrMenuOpen ? Style.button.hover.fill : Style.button.fill)
                                    border.width: 0
                                    tip: I18n.tr("Recognize text · right click: engine")
                                    shortcut: "Ctrl+T"
                                    Icon {
                                        anchors.centerIn: parent
                                        name: "text-recognize"
                                        color: ocrBtn.on ? Theme.well : Theme.inkBright
                                        SequentialAnimation on opacity {
                                            running: win.ocrBusy
                                            loops: Animation.Infinite
                                            alwaysRunToEnd: true
                                            NumberAnimation { to: 0.3; duration: 400 }
                                            NumberAnimation { to: 1; duration: 400 }
                                        }
                                    }
                                    onClicked: {
                                        win.styleOpen = false
                                        win.ocrMenuOpen = false
                                        win.runOcr()
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        acceptedButtons: Qt.RightButton
                                        onClicked: { win.styleOpen = false; win.ocrMenuOpen = !win.ocrMenuOpen }
                                    }
                                }

                                // Copy selected OCR text (or ALL)
                                TextButton {
                                    visible: win.ocrFullText !== ""
                                    height: 30; width: ocrAllLbl.implicitWidth + 14
                                    border.color: Theme.gold
                                    tip: I18n.tr("Copy the recognized text")
                                    Text {
                                        id: ocrAllLbl
                                        anchors.centerIn: parent
                                        text: win.ocrSelStart >= 0 ? I18n.trc("copy recognized", "Text") : I18n.trc("copy recognized", "All")
                                        color: Theme.gold
                                        font.family: Theme.fontUi
                                        font.pixelSize: Theme.fLabel
                                        font.weight: Font.Bold
                                        font.letterSpacing: Theme.track
                                        font.capitalization: Theme.caps
                                    }
                                    onClicked: {
                                        const sel = win.ocrSelectedText()
                                        if (sel !== "") win.copyOcrText(sel, I18n.tr("Selected text copied ✓"))
                                        else win.copyOcrText(win.ocrFullText, I18n.tr("All text copied ✓"))
                                    }
                                }

                                // Search by the selected picture in the browser
                                GlyphButton {
                                    height: 30; width: 34
                                    border.width: 0
                                    icon: "image-search"; tip: I18n.tr("Search in Google"); shortcut: "Ctrl+G"
                                    onClicked: win.search()
                                }

                                Rectangle { width: 1; height: 18; color: Theme.line; anchors.verticalCenter: parent.verticalCenter }

                                // Copy
                                TextButton {
                                    height: 30
                                    border.width: 0
                                    text: I18n.tr("Copy"); labelFont: Theme.fontUi
                                    tip: I18n.tr("To the clipboard"); shortcut: "Ctrl+C"
                                    onClicked: win.exportSelection("copy")
                                }

                                // Primary Save (Ryoku inversion)
                                TextButton {
                                    height: 30
                                    on: true; border.width: 0
                                    color: lit ? Theme.ink : Style.button.on.fill
                                    text: I18n.tr("Save"); labelFont: Theme.fontUi
                                    tip: I18n.tr("Save as PNG"); shortcut: "Ctrl+S"
                                    onClicked: win.exportSelection("save")
                                }

                                // Close
                                GlyphButton {
                                    height: 30; width: 30; quiet: true
                                    color: lit ? Theme.red : Style.quiet.fill
                                    icon: "window-close"; tip: I18n.tr("Close"); shortcut: "Esc"
                                    onClicked: root.askClose()
                                }
                            }
                        }
                    }
                }

                Modal {
                    anchors.fill: parent
                    open: win.asking === "close"
                    title: I18n.tr("Save the marks?")
                    safe: stay
                    onDismissed: win.asking = ""
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        text: I18n.tr("The marks on this screenshot were neither saved nor copied.")
                        color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    buttons: [
                        TextButton { id: stay; text: I18n.tr("Cancel"); onClicked: win.asking = "" },
                        TextButton { text: I18n.tr("Don't save"); onClicked: root.closeAll() },
                        TextButton { text: I18n.tr("Save"); on: true; onClicked: { win.asking = ""; win.exportSelection("save") } }
                    ]
                }

                // asked once: the answer is remembered
                Modal {
                    anchors.fill: parent
                    open: win.asking === "search"
                    title: I18n.tr("Search in Google")
                    safe: keepHere
                    onDismissed: win.asking = ""
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        text: I18n.tr("The picture will be sent to Google. You are asked this only once.")
                        color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    buttons: [
                        TextButton { id: keepHere; text: I18n.tr("Cancel"); onClicked: win.asking = "" },
                        TextButton { text: I18n.trc("shot", "Send"); on: true; onClicked: { win.asking = ""; Config.set("capture.search_ok", true); win.exportSelection("search") } }
                    ]
                }
            }
        }
    }
}
