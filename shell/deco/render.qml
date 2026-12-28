// Renders a window-frame package (Frame.qml + Button.qml) to PNG slices for an Aurorae SVG theme.
// Run by kvarts-wmdeco:
//   QT_QPA_PLATFORM=offscreen QML_XHR_ALLOW_FILE_READ=1 \
//     qml6 -I stub render.qml -- jobs.json
// jobs.json: { src: package dir, out: output dir, scale: 2, pal: {paper well ink faint line accent red raised
//   radius border titleHeight buttonSize gap icons}, style: the parts of the rice, as Style.data in the shell,
//   frames: [{ act, max, w, h, slices: [{ id, x, y, w, h }] }],
//   buttons: [{ name, kind, act, max, hovered, pressed, enabled, size }] }
// Pictures are drawn `scale` times larger so they stay sharp on HiDPI screens. Prints "KD_DONE failed=N".
import QtQuick
import QtQuick.Window

Window {
    id: win
    width: 64; height: 64
    visible: true
    color: "transparent"
    property var env: ({})

    function readJobs() {
        const args = Qt.application.arguments
        const path = args[args.length - 1]
        const x = new XMLHttpRequest()
        x.open("GET", "file://" + path, false)
        x.send()
        return JSON.parse(x.responseText)
    }

    property int pending: 0
    property int failed: 0
    function done() { pending--; if (pending === 0) { console.warn("KD_DONE failed=" + failed); Qt.quit() } }

    function palette() {
        return Qt.createQmlObject(`import QtQuick; QtObject {
            property bool act; property bool max
            property color bg; property color fg; property color line; property color accent; property color red
            property color hover; property color well; property real radius; property int border
            property int titleHeight; property int buttonSize; property int gap; property string icons; property var style }`, win)
    }
    function fill(o, act, max) {
        const p = env.pal
        o.act = act; o.max = max
        o.bg = act ? p.paper : p.well; o.fg = act ? p.ink : p.faint
        o.line = p.line; o.accent = p.accent; o.red = p.red; o.hover = p.raised; o.well = p.well
        o.radius = max ? 0 : p.radius; o.border = p.border; o.titleHeight = p.titleHeight
        o.buttonSize = p.buttonSize; o.gap = p.gap; o.icons = p.icons
        o.style = env.style || null
        return o
    }

    Item { id: stage; width: 4096; height: 4096 }

    function grab(item, file) {
        pending++
        item.grabToImage(r => { if (!r.saveToFile(file)) { failed++; console.warn("KD cannot save", file) } item.destroy(); done() })
    }

    Component.onCompleted: {
        env = readJobs()
        const s = env.scale || 2
        const frame = Qt.createComponent("file://" + env.src + "/Frame.qml")
        const button = Qt.createComponent("file://" + env.src + "/Button.qml")
        if (frame.status !== Component.Ready) { console.warn("KD Frame.qml:", frame.errorString()); Qt.exit(1); return }
        if (button.status !== Component.Ready) { console.warn("KD Button.qml:", button.errorString()); Qt.exit(1); return }
        pending++   // held until every grab is queued
        for (const f of env.frames || []) {
            const pal = fill(palette(), f.act, f.max)
            for (const sl of f.slices) {
                // a clipped window onto the full frame, scaled up
                const clip = Qt.createQmlObject(`import QtQuick; Item { clip: true }`, stage)
                clip.width = sl.w * s; clip.height = sl.h * s
                const holder = Qt.createQmlObject(`import QtQuick; Item { transformOrigin: Item.TopLeft }`, clip)
                holder.width = f.w; holder.height = f.h; holder.scale = s
                holder.x = -sl.x * s; holder.y = -sl.y * s
                const o = frame.createObject(holder, { pal: pal })
                o.anchors.fill = holder
                grab(clip, env.out + "/" + sl.id + ".png")
            }
        }
        for (const b of env.buttons || []) {
            const pal = fill(palette(), b.act, b.max)
            const box = Qt.createQmlObject(`import QtQuick; Item {}`, stage)
            box.width = b.size * s; box.height = b.size * s
            const holder = Qt.createQmlObject(`import QtQuick; Item { transformOrigin: Item.TopLeft }`, box)
            holder.width = b.size; holder.height = b.size; holder.scale = s
            const o = button.createObject(holder, { pal: pal, kind: b.kind })
            o.hovered = b.hovered; o.pressed = b.pressed; o.enabled = b.enabled
            o.x = (b.size - o.width) / 2; o.y = (b.size - o.height) / 2
            grab(box, env.out + "/" + b.name + ".png")
        }
        done()
    }
}
