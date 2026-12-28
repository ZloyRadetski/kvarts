pragma Singleton
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

// Glass behind our own windows. KWin's effect `kvartsglass` draws it (docs/GLASS.md); here every window is told where its
// plates are. `Surface { material: … }` does that by itself. A part of a panel paints what lies right on the panel through
// `ink`; a package needs nothing else of this.
Singleton {
    id: root
    // the effect is at work: kvarts-wmd and the effect keep this file while it is. Without it glass is painted dense
    property bool active: false
    // something of `win` is pressed at `at` (of the window), or let go: the plates of glass there light up (PressLight)
    signal touched(var win, point at, bool down)
    // Tell of presses in `win` from now on. What lies on a plate is often its sibling and takes the press for itself, so
    // one item lies over the whole window; it only looks and takes nothing.
    function watch(win) {
        const over = win.contentItem
        for (let i = 0; i < over.children.length; i++) if (over.children[i].objectName === "kvartsPress") return
        catcher.createObject(over, { win })
    }
    Component {
        id: catcher
        Item {
            id: all
            property var win
            objectName: "kvartsPress"
            anchors.fill: parent
            z: 10000
            PointHandler {
                function tell() { root.touched(all.win, point.scenePosition, active) }
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onActiveChanged: tell()
                onPointChanged: if (active) tell()
            }
        }
    }
    FileView {
        path: (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/glass-active"
        watchChanges: true
        printErrors: false
        onLoaded: root.active = true
        onLoadFailed: root.active = false
        onFileChanged: reload()
    }

    // the surfaces whose glass is light now, "<layer>@<screen>": 1, told by the effect. `GlassTone` turns the colours on them
    property var lights: ({})
    FileView {
        path: (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/glass-light"
        watchChanges: true
        printErrors: false
        onLoaded: { try { root.lights = JSON.parse(text()) } catch (e) {} }
        onLoadFailed: root.lights = {}
        onFileChanged: reload()
    }
    // a colour for what lies right on `bar`: turned while its glass is light, else as it is
    function ink(bar, colour) { return bar && bar.tone ? bar.tone.of(colour) : colour }

    Component { id: sheet; Region {} }
    property var sheets: []         // { win, region }: a window has one region, made of those of its plates

    // `region` belongs (`on`) or no longer belongs to the glass of `win`
    function put(win, region, on) {
        if (!win) return
        let s = sheets.find(s => s.win === win)
        if (!s) {
            if (!on) return
            s = { win, region: sheet.createObject(root) }
            sheets.push(s)
            const gone = s
            win.Component.destruction.connect(() => { root.sheets = root.sheets.filter(o => o !== gone); gone.region.destroy() })
        }
        const all = Array.from(s.region.regions).filter(r => r && r !== region)
        if (on) all.push(region)
        s.region.regions = all
        win.BackgroundEffect.blurRegion = all.length ? s.region : null
    }
}
