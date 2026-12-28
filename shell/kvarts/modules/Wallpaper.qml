import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import QtQuick.Effects
import Qt.labs.folderlistmodel
import Kvarts 1.0
import Kvarts.Controls 1.0

// The desktop background (Settings → Appearance); every monitor may have its own. The picture is `wallpaper.path`, or with a slideshow
// the pictures of a folder in turn. A new picture comes in over the old one with `wallpaper.transition`
// (none | fade | slide | zoom | wipe | circle), taking anim.wallpaper_ms with anim.wallpaper_curve.
PanelWindow {
    id: win
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: Theme.well
    readonly property bool glass: false         // the picture is in this window, there is nothing behind it to blur
    // …so the widgets bend this small copy of it. Drawn again only when the picture changes, and only for a rice with glass cards
    readonly property var glassPicture: small.item
    Loader {
        id: small
        active: Glass.active && !!Style.matter.card?.glass && !win.held
        sourceComponent: ShaderEffectSource {
            sourceItem: pictures; visible: false; width: 0; height: 0
            textureSize: Qt.size(Math.ceil(win.width / 4), Math.ceil(win.height / 4))
        }
    }
    // at session start the window comes with its picture, never empty: until then the login screen's last frame stays
    property bool held: true
    visible: !held
    // when the desktop is on the screen, for measuring a login: journalctl --user -b | grep "desktop shown"
    onHeldChanged: console.info("desktop shown on " + (win.screen ? win.screen.name : "?") + (picReady ? "" : early.status === Image.Ready ? " (ready copy)" : " (picture not ready)"))
    WlrLayershell.layer: WlrLayer.Background
    // KWin takes the window type from this name: only "desktop" makes it the desktop, which Overview draws under the windows
    WlrLayershell.namespace: "desktop"
    // notes and lists on the desktop are typed into after a click
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
    // KWin's "close window" (Super + middle click) reaches the desktop too: it comes straight back
    onClosed: comeBack.restart()
    Timer { id: comeBack; interval: 50; onTriggered: { win.visible = false; win.visible = true } }

    readonly property string chosen: String(Config.get("wallpaper.path", "", win.screen)).trim()
    readonly property string effect: {
        const e = Config.get("wallpaper.transition", "fade")
        return Anim.less && e !== "none" ? "fade" : e
    }
    // ---- slideshow
    readonly property bool slideshow: Config.get("wallpaper.slideshow", false, win.screen)
    // the folder to go through: its own setting, else the folder of the chosen picture
    readonly property string folder: {
        const f = String(Config.get("wallpaper.folder", "", win.screen)).trim()
        if (f) return f.replace(/^~(?=\/|$)/, Quickshell.env("HOME"))
        return chosen.includes("/") ? chosen.substring(0, chosen.lastIndexOf("/")) : ""
    }
    readonly property int minutes: Math.max(1, Number(Config.get("wallpaper.interval", 10, win.screen)))
    readonly property bool shuffle: Config.get("wallpaper.shuffle", true, win.screen)
    property int index: -1
    FolderListModel {
        id: pics
        folder: win.slideshow && win.folder ? "file://" + win.folder : ""
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.avif", "*.jxl", "*.bmp", "*.JPG", "*.JPEG", "*.PNG"]
        showDirs: false
        sortField: FolderListModel.Name
        onStatusChanged: if (status === FolderListModel.Ready) win.start()
    }
    // the slideshow starts at the chosen picture when it is in the folder
    function start() {
        if (!slideshow || pics.count === 0) { index = -1; return }
        let i = -1
        for (let k = 0; k < pics.count; k++) if (pics.get(k, "filePath") === chosen) { i = k; break }
        index = i >= 0 ? i : 0
    }
    function next() {
        if (pics.count < 2) return
        if (shuffle) { let i; do i = Math.floor(Math.random() * pics.count); while (i === index); index = i }
        else index = (index + 1) % pics.count
    }
    Timer { interval: win.minutes * 60000; repeat: true; running: win.slideshow && pics.count > 1; onTriggered: win.next() }

    readonly property string target: slideshow && index >= 0 && index < pics.count ? pics.get(index, "filePath") : chosen
    onTargetChanged: { show(target); Qt.callLater(tellShown) }
    // the theme may take its colours from the wallpaper (theme.wallpaper): only this window knows which picture a slideshow is at
    // (the index too: a slideshow that begins at the chosen picture leaves `target` as it was)
    onIndexChanged: Qt.callLater(tellShown)
    onSlideshowChanged: { start(); Qt.callLater(tellShown) }
    function tellShown() { if (slideshow && index >= 0 && win.screen) shownFile.setText(target) }
    FileView {
        id: shownFile
        preload: false
        path: win.screen ? (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/wallpaper/" + win.screen.name : ""
    }
    Component.onCompleted: {
        show(target)
        if (!Config.get("anim.startup", true) || !Anim.on || Shell.revealed) {
            startupPending = false
            if (picReady) held = false
        } else {
            maybeReveal()
        }
    }

    // ---- the change: two pictures stay loaded; the new one is decoded in the one underneath, and only when
    // it is ready does it start coming in over the other (nothing is ever reloaded, so no black flash)
    property real prog: 1
    property int top: 0                    // which of the two is showing
    property string pending: ""
    readonly property var layers: [picA, picB]
    readonly property int ms: Anim.dur("wallpaper")
    NumberAnimation { id: run; target: win; property: "prog"; from: 0; to: 1; duration: win.ms; easing.type: Anim.curve("wallpaper"); onFinished: win.land() }
    // the incoming picture is now the showing one
    function land() {
        run.stop()
        const old = layers[top], nw = layers[1 - top]
        if (!nw.incoming) return
        nw.incoming = false; old.outgoing = false
        nw.z = 1; old.z = 0
        old.source = ""
        top = 1 - top
        prog = 1
    }
    function show(path) {
        const url = path ? "file://" + path : ""
        if (run.running) land()                                // a change in the middle of another: finish that one
        const cur = layers[top], nxt = layers[1 - top]
        if (url === cur.source.toString() && !pending) return
        if (pending && url === pending) return
        // (no picture is never "ready", so there is nothing to wait for: it is simply taken away)
        if (cur.source.toString() === "" || url === "" || effect === "none" || ms === 0) {
            nxt.source = ""; pending = ""; cur.source = url; return
        }
        pending = url
        nxt.incoming = false
        nxt.source = url
        go()
    }
    // it cannot be read: the old one stays, and the same file may be asked for again
    function failed(url) {
        if (!pending || url !== pending) return
        pending = ""
        layers[1 - top].source = ""
    }
    // start once the new picture has been decoded
    function go() {
        const cur = layers[top], nxt = layers[1 - top]
        if (!pending || nxt.source.toString() !== pending || nxt.status !== Image.Ready) return
        pending = ""
        nxt.incoming = true; cur.outgoing = true
        nxt.z = 2; cur.z = 1
        prog = 0
        run.restart()
    }

    // Session start: the login screen ends on this same picture, so it is simply there from the first frame, still;
    // the widgets (and the panel) come in over it once Shell.revealed and KWin has had time to show that frame.
    property bool startupPending: true
    readonly property bool picReady: Config.ready && (win.target === "" || layers[top].status === Image.Ready || layers[top].status === Image.Error)
    function maybeReveal() {
        if (startupPending && Shell.revealed && picReady && !revealDelay.running) {
            revealDelay.start()
        }
    }
    Connections {
        target: Shell
        function onRevealedChanged() { win.maybeReveal() }
    }
    onPicReadyChanged: { if (picReady) held = false; maybeReveal() }
    // The first picture is the ready copy below (the one KWin's curtain shows): it is there in a few milliseconds, before the
    // configuration, while the original takes a few hundred to decode. The original takes its place, unseen, once it is ready.
    readonly property string curtainFile: win.curtainDir + "/" + (win.screen ? win.screen.name : "") + ".bmp"
    Timer { interval: 2000; running: win.held; onTriggered: win.held = false }
    Timer { id: revealDelay; interval: 150; onTriggered: win.startupPending = false }
    Timer { interval: 2200; running: win.startupPending; onTriggered: win.startupPending = false }

    // ---- a ready copy in the monitor's own size, which KWin shows from its first frame at the next login until this window
    // is there (kwin/curtain). A slideshow starts at the chosen picture, so only that one is kept
    readonly property string curtainDir: (Quickshell.env("XDG_CACHE_HOME") || Quickshell.env("HOME") + "/.cache") + "/kvarts/curtain"
    readonly property bool curtainWanted: win.picReady && !win.startupPending && win.prog === 1 && !win.pending
    readonly property string curtainOf: (win.slideshow ? win.chosen : win.target) + " " + win.width + "x" + win.height
    onCurtainOfChanged: keepCopy.restart()
    onCurtainWantedChanged: if (curtainWanted) keepCopy.restart()
    Timer { id: keepCopy; interval: 5000; onTriggered: if (win.curtainWanted && (!win.slideshow || win.target === win.chosen || win.index === 0)) curtainFolder.running = true }
    Process {
        id: curtainFolder
        command: ["mkdir", "-p", win.curtainDir]
        onExited: {
            const file = win.curtainFile, part = win.curtainDir + "/" + win.screen.name + ".part.bmp"
            if (win.target === "") { Quickshell.execDetached(["rm", "-f", file]); return }
            const dpr = win.devicePixelRatio
            win.layers[win.top].grabToImage(r => { if (r.saveToFile(part)) Quickshell.execDetached(["mv", "-f", part, file]) },
                                            Qt.size(Math.round(win.width * dpr), Math.round(win.height * dpr)))
        }
    }

    // what lies around the desktop while the widgets are edited
    Loader {
        anchors.fill: parent
        active: stage.small > 0
        sourceComponent: Rectangle { color: Theme.sheet; CrossGrid { anchors.fill: parent } }
    }

    // the whole desktop: made smaller for the widget editor, which lies around it
    Item {
        id: stage
        readonly property real small: widgets.item ? widgets.item.shrink : 0
        width: parent.width; height: parent.height
        transform: [
            Scale { xScale: widgets.item?.viewK ?? 1; yScale: widgets.item?.viewK ?? 1 },
            Translate { x: widgets.item?.viewX ?? 0; y: widgets.item?.viewY ?? 0 }
        ]

        // both pictures, moved together by the parallax of the widget layer
        Item {
            id: pictures
            anchors.fill: parent
            clip: stage.small > 0
            transform: Matrix4x4 { matrix: widgets.item ? widgets.item.sheetMatrix(0, 0, 0) : Qt.matrix4x4() }
            Item {
                anchors.fill: parent
                transform: [
                    Scale { origin.x: win.width / 2; origin.y: win.height / 2; xScale: widgets.item?.zoom ?? 1; yScale: widgets.item?.zoom ?? 1 },
                    Translate { x: widgets.item ? widgets.item.leanX * widgets.item.reach : 0; y: widgets.item ? widgets.item.leanY * widgets.item.reach : 0 }
                ]
                WallpaperPic { id: picA; host: win }
                WallpaperPic { id: picB; host: win }
                Image {
                    id: early
                    anchors.fill: parent; z: 5
                    // read at once (about 10 ms): Qt decodes one picture after another, behind an original it would wait its turn
                    cache: false; asynchronous: false; fillMode: Image.PreserveAspectCrop
                    Component.onCompleted: if (win.held) source = "file://" + win.curtainFile
                    onStatusChanged: if (status === Image.Ready) win.held = false
                    // not needed any more: frees its memory too
                    readonly property bool over: win.picReady
                    onOverChanged: if (over) source = ""
                }
            }
        }

        // the frame itself is drawn in `selectionTop`, over the widgets and the cut-out picture
        DesktopSelection { enabled: stage.small === 0; anchors.fill: parent; z: 10; frameHost: selectionTop }
        // over the selection area: a widget's buttons and fields take their own presses, everything else goes through to it
        // Built after the picture is on the screen, in pieces between frames: they are the slow part of the desktop, and
        // building them first kept the picture of the second monitor waiting
        Loader {
            id: widgets
            anchors.fill: parent; z: 11
            asynchronous: true
            active: false
            Timer { interval: 30; running: !win.held && Config.ready; onTriggered: widgets.active = true }
            readonly property bool away: win.startupPending || status !== Loader.Ready
            sourceComponent: Widgets {
                screen: win.screen
                picture: win.prog === 1 && !win.pending ? win.target : ""
            }
            opacity: away ? 0 : 1
            scale: away ? 0.96 : 1.0
            transform: Translate {
                y: widgets.away ? 22 : 0
                Behavior on y { enabled: Anim.on; NumberAnimation { duration: Anim.ms(520); easing.type: Easing.OutCubic } }
            }
            Behavior on scale { enabled: Anim.on; NumberAnimation { duration: Anim.ms(520); easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: Anim.on; NumberAnimation { duration: Anim.ms(460); easing.type: Easing.OutCubic } }
        }
        Item { id: selectionTop; anchors.fill: parent; z: 20; enabled: false }
    }

    Loader {
        anchors.fill: parent
        active: stage.small > 0 || (widgets.item?.editing ?? false)
        sourceComponent: WidgetEditor { host: widgets.item }
    }
}
