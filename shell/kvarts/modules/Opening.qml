import Quickshell
import Quickshell.Io
import QtQuick
import Kvarts 1.0

// The desktop opens out of the dark after the login screen has gone out (anim.login = "glitch"): one movement for all
// monitors, drawn by every Wallpaper over its picture. The panel and the widgets come after it (`open`).
// It plays only when kwin/curtain says that this is a login, never when the shell restarts in the middle of work.
Scope {
    id: root
    property bool active: false      // this process draws the wallpaper
    // read at once, before the first frame: later would be a flash of the wallpaper
    readonly property bool dark: active && mark.text() !== ""
    property real progress: 0
    readonly property bool open: !dark || progress >= 0.7   // far enough for what lies on the wallpaper to come in
    readonly property bool over: !dark || progress >= 1
    readonly property real seed: Math.random()
    readonly property string effect: Anim.less ? "fade" : Config.get("anim.login_open", "iris")

    readonly property string runtime: Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")
    FileView { id: mark; path: root.runtime + "/opening"; blockLoading: true; printErrors: false }

    // a window is on the screen, still black
    function shown() { if (dark && progress === 0) last.start() }
    // …and one has everything it needs
    property var done: ({})
    function ready(name) {
        done[name] = true
        if (Quickshell.screens.every(s => done[s.name])) start()
    }
    function start() {
        if (!dark || run.running || progress > 0) return
        last.stop()
        console.info("desktop opens: " + effect)
        run.start()
    }
    // the dark must not last because of one slow picture or widget
    Timer { id: last; interval: 900; onTriggered: root.start() }
    // whatever happens to the windows, the panel must come
    Timer { interval: 4000; running: root.dark; onTriggered: root.start() }
    SequentialAnimation {
        id: run
        PauseAnimation { duration: 50 }     // KWin shows the first black frame of the window
        NumberAnimation { target: root; property: "progress"; from: 0; to: 1; duration: Anim.ms(Config.get("anim.login_open_ms", 1000)); easing.type: Easing.InOutSine }
    }

    // for the next login: kwin/curtain looks for this file before anything of the shell runs
    readonly property bool wanted: Anim.on && Config.get("anim.startup", true) && Config.get("anim.login", "glitch") === "glitch"
    readonly property bool known: active && Config.ready
    onWantedChanged: keep()
    onKnownChanged: keep()
    function keep() {
        if (!known) return
        const dir = (Quickshell.env("XDG_CACHE_HOME") || Quickshell.env("HOME") + "/.cache") + "/kvarts/curtain"
        Quickshell.execDetached(["sh", "-c", wanted ? 'mkdir -p "$1" && touch "$1/dark"' : 'rm -f "$1/dark"', "sh", dir])
    }
}
