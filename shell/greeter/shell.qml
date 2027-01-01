import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import QtQuick
import Kvarts 1.0

// Host of the `greeter` slot. A package is an Item that gets `greeter` (the object below) and draws it;
// it opens no windows and never talks to the login service itself.
// Under greetd (GREETD_SOCK) this is the real login screen; else a preview in a window, where nothing
// typed is checked against the system.
//   KVARTS_GREETER_PACKAGE  url of the package's Main.qml
//   KVARTS_GREETER_DATA     greeter.json: who can log in and into what (real login only)
//   KVARTS_GREETER_SPLASH   what the boot splash showed last, as JSON (only right after the boot)
//   KVARTS_GREETER_SHOT     save a picture there and quit (preview only)
ShellRoot {
    id: root
    readonly property bool real: (Quickshell.env("GREETD_SOCK") || "") !== ""
    readonly property string shot: Quickshell.env("KVARTS_GREETER_SHOT") || ""
    // read before anything is drawn: the screen is never shown without a user
    readonly property var known: root.real ? root.read(data.text()) : ({ users: [], sessions: [] })
    // a missing or broken file must not lock anybody out: the name is typed then, and Kvarts is started. A file of an
    // older `apply` (one user, no leave_ms) reads as it is
    function read(text) {
        let d = {}
        try { d = JSON.parse(text) || {} } catch (e) { console.warn("greeter.json:", e) }
        const users = Array.isArray(d.users) ? d.users.filter(u => typeof u === "string" && u !== "") : []
        let sessions = Array.isArray(d.sessions) ? d.sessions.filter(s => s && s.command) : []
        if (!sessions.length) sessions = [{ name: "Kvarts", command: "/usr/local/bin/kvarts-session",
                                            env: ["XDG_SESSION_TYPE=wayland", "XDG_CURRENT_DESKTOP=Kvarts", "XDG_SESSION_DESKTOP=Kvarts"] }]
        return Object.assign({}, d, { users, sessions })
    }

    // by seconds: a package may show them (clock_format), and a clock that stands still looks like a hung screen. A tick
    // that changes no text on the screen draws nothing
    SystemClock { id: clock; precision: SystemClock.Seconds }
    FileView { id: data; path: Quickshell.env("KVARTS_GREETER_DATA") || ""; printErrors: false; blockLoading: true }

    QtObject {
        id: backend
        readonly property date now: clock.date
        readonly property var users: root.real ? root.known.users : [Quickshell.env("USER") || "user"]
        property int user: 0
        property string typed: ""         // a name typed in "Other user", "" = the listed one
        readonly property string name: typed || users[user] || ""
        readonly property var sessions: root.real ? root.known.sessions.map(s => s.name) : ["Kvarts", "Plasma"]
        property int session: 0
        property var layouts: root.real ? [""] : ["EN", "RU"]
        property int layout: 0
        property bool waiting: false      // the answer is being checked
        property bool failed: false
        property bool launching: false    // password accepted, playing exit animation before launch
        // the splash to go on from: { package, dir, cells, background, ink, … its own settings }, null = none
        readonly property var splash: { try { return JSON.parse(Quickshell.env("KVARTS_GREETER_SPLASH") || "null") } catch (e) { return null } }
        // the wallpaper the desktop will start with on that monitor ("" = not known)
        function desktopPicture(name) { const d = root.known.desktop || {}; return d[name] || d[""] || "" }
        // how long the login screen takes to turn into the desktop: the user's animation settings, 0 = at once
        readonly property int leaveMs: root.known.leave_ms ?? 240
        // "glitch" and "fade" end in the dark, "wave" on the desktop's wallpaper; an export of an older `apply` knows only that
        readonly property string leave: ["glitch", "fade"].includes(root.known.leave) ? root.known.leave : "wave"
        property bool gone: false         // …and the screen is dark now (Screens.qml)
        onGoneChanged: if (launching && gone) { launchTimer.interval = 40; launchTimer.restart() }   // two frames, to be shown
        property string info: ""          // what happened, in words
        property string secret: ""        // held only until greetd asks for it
        property bool asked: false        // greetd waits for one more answer
        property string said: ""          // what the system said during this attempt
        // about a typed name nothing is passed on: a message like "the account is locked" tells that the account exists
        readonly property bool listed: typed === ""
        readonly property string refused: listed ? "" : I18n.tr("Sign-in failed. Check the name and the password.")

        function clear() { failed = false; info = "" }
        function submit(password) {
            if (waiting || name === "") return
            clear(); waiting = true
            if (!root.real) { secret = password; check.start(); return }
            if (asked) { asked = false; Greetd.respond(password); return }
            secret = password; said = ""
            Greetd.createSession(name)
        }
        function abandon() { if (root.real && (asked || waiting)) Greetd.cancelSession(); asked = false; waiting = false; secret = "" }
        function selectUser(i) { if (i === user && typed === "") return; abandon(); user = i; typed = ""; clear() }
        function otherUser(other) {
            const at = users.indexOf(other)
            if (at >= 0) { selectUser(at); return }
            if (other === typed) return
            abandon(); typed = other; clear()
        }
        function selectSession(i) { session = i }
        function nextLayout() {
            const next = (layout + 1) % layouts.length
            if (root.real) Quickshell.execDetached(root.keyboard.concat(["setLayout", "u", String(next)]))
            layout = next
        }
        function power(what, words) { if (root.real) Quickshell.execDetached(["systemctl", what]); else info = words }
        function suspend() { power("suspend", I18n.tr("Preview: sleep")) }
        function reboot() { power("reboot", I18n.tr("Preview: restart")) }
        function poweroff() { power("poweroff", I18n.tr("Preview: shut down")) }
    }

    Connections {
        target: root.real ? Greetd : null
        function onAuthMessage(message, error, responseRequired, echoResponse) {
            if (!responseRequired) {
                if (backend.listed && message) { backend.said += (backend.said ? "\n" : "") + message; backend.info = backend.said }
                return
            }
            if (backend.secret !== "") { const s = backend.secret; backend.secret = ""; Greetd.respond(s); return }
            backend.info = message; backend.asked = true; backend.waiting = false
        }
        // greetd's own description ("pam_authenticate: AUTH_ERR") says nothing to a person: the system's words or ours
        function onAuthFailure(message) { backend.secret = ""; backend.asked = false; backend.waiting = false; backend.info = backend.refused || backend.said; backend.failed = true }
        function onError(error) { backend.abandon(); backend.info = backend.refused || backend.said || error }
        function onLaunched() { console.log("kvarts-greeter: launched") }     // scripts/kvarts-greeter ends the KWin
        function onReadyToLaunch() {
            backend.launching = true
            launchTimer.restart()
        }
    }

    Timer {
        id: launchTimer
        // Screens.qml: the login screen is gone by then. Into the dark it says so itself: the shader may start late, and what
        // is drawn when the session starts stays on the monitors
        interval: backend.leaveMs + (backend.leave === "wave" ? 60 : 500)
        onTriggered: {
            const s = root.known.sessions[backend.session]
            console.log("kvarts-greeter: launching")
            // not quitting here: the window must outlive its KWin, or the last frame, which stays on the monitors, is empty
            Greetd.launch([s.command], s.env, false)
        }
    }

    // the preview answers like the real thing: the password "wrong" is refused
    Timer {
        id: check
        interval: 600
        onTriggered: {
            backend.waiting = false
            backend.failed = backend.secret === "wrong" || backend.secret === ""
            backend.info = backend.failed ? "" : I18n.tr("Preview: the session would start now")
            backend.secret = ""
        }
    }

    // keyboard layouts of the login screen's own KWin
    readonly property var keyboard: ["busctl", "--user", "--json=short", "call", "org.kde.keyboard", "/Layouts", "org.kde.KeyboardLayouts"]
    Process {
        id: layoutList
        running: root.real
        command: root.keyboard.concat(["getLayoutsList"])
        stdout: StdioCollector { onStreamFinished: { try { backend.layouts = JSON.parse(text).data[0].map(l => l[0].toUpperCase()) } catch (e) {} } }
    }
    Process {
        id: current
        running: root.real
        command: root.keyboard.concat(["getLayout"])
        stdout: StdioCollector { onStreamFinished: { try { backend.layout = JSON.parse(text).data[0] } catch (e) {} } }
    }
    // KWin signals every change: listen instead of polling
    Process {
        running: root.real
        command: ["busctl", "--user", "--json=short", "monitor", "--match", "type='signal',interface='org.kde.KeyboardLayouts'"]
        stdout: SplitParser {
            onRead: line => {
                try {
                    const m = JSON.parse(line)
                    if (m.member === "layoutChanged") backend.layout = [].concat(m.payload.data)[0]
                    else if (m.member === "layoutListChanged") layoutList.running = true
                } catch (e) {}
            }
        }
    }

    // the real screen lives in its own file: its window type needs a Wayland session even to be loaded
    Loader { id: screens; Component.onCompleted: if (root.real) setSource("Screens.qml", { greeter: backend }) }

    LazyLoader {
        active: !root.real
        FloatingWindow {
            title: I18n.tr("Login screen preview")
            implicitWidth: 1280; implicitHeight: 720
            color: "black"     // data: a screen before anything is shown
            Page { id: page; greeter: backend }
            Timer {
                running: root.shot !== ""; interval: 1500
                onTriggered: page.grabToImage(r => { r.saveToFile(root.shot); Qt.quit() })
            }
        }
    }
}
