pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The shell: state shared between its parts, which run as separate processes (docs/ARCHITECTURE.md §7), so it
// lives in kvarts-shelld (shell.sock) and this is its client: it only mirrors the snapshot.
//   Shell.popup               the name of the open popup, "" = none (one at a time; names: `popup` in slots.toml:
//                             "launcher", "session_menu", "clipboard")
//   Shell.isOpen(name)        is that popup open? (binds: `visible: Shell.isOpen("launcher")`)
//   Shell.toggle(name)        open it, or close it if open (opening one closes the other)
//   Shell.open(name)          open it
//   Shell.close(name)         close it (a popup closes itself like this: `Shell.close("launcher")`)
//   Shell.output              the screen the popup's shortcut was pressed on ("" = no preference)
//   Shell.editPanel(screen)   edit the panel of that screen in place (panels with a BarEditor)
//   Shell.openSettings(page)
//   Shell.notify(summary, body, icon)   a notification on the screen
// The shortcuts of the popups are handled by kvarts-shelld itself. From a terminal or a key binding:
// `kvarts-ctl popup <name> [toggle|open|close]` (also `kvarts-ctl launcher|session-menu|clipboard`).
// Deprecated, read-only: Shell.launcher, Shell.sessionMenu, Shell.clipboard (use Shell.isOpen) and
// Shell.toggleLauncher(), Shell.toggleSessionMenu(), Shell.toggleClipboard() (use Shell.toggle).
Singleton {
    id: root
    property string popup: ""       // the open popup; set only from the snapshot
    property string output: ""      // the screen the shortcut was pressed on ("" = no preference)
    property bool revealed: false   // true once core session slots are ready for synchronized startup reveal
    readonly property bool connected: sock.connected

    function isOpen(name) { return popup === name }
    function toggle(name) { send({ cmd: "toggle", popup: name }) }
    function open(name) { send({ cmd: "set", popup: name, open: true }) }
    function close(name) { send({ cmd: "set", popup: name, open: false }) }

    // deprecated compatibility for third-party packages
    readonly property bool launcher: popup === "launcher"
    readonly property bool sessionMenu: popup === "session_menu"
    readonly property bool clipboard: popup === "clipboard"
    function toggleLauncher() { toggle("launcher") }
    function toggleSessionMenu() { toggle("session_menu") }
    function toggleClipboard() { toggle("clipboard") }

    // The editor of a panel (BarEditor). `screen`: whose panel; without it, the one of the screen the pointer is on
    property string editorScreen: ""
    function editPanel(screen) { editorScreen = screen ? screen.name : ""; open("panel_editor") }

    // open the Kvarts Settings app, on a page (e.g. "sound") or at its start
    function openSettings(page) { Quickshell.execDetached(page ? ["kvarts-settings", page] : ["kvarts-settings"]) }

    function notify(summary, body, icon) { Quickshell.execDetached(["notify-send", "-a", "Kvarts", "-i", icon || "dialog-information", summary, body || ""]) }

    // used by the slot hosts (shell/kvarts), not by packages
    // loadFailed is queued if shell.sock is still connecting so instant QML syntax errors are never dropped
    property var pendingFailures: []
    function alive(slot) { send({ cmd: "alive", slot, pid: Number(Quickshell.processId) }) }
    function loadFailed(slot, url, reason) {
        const msg = { cmd: "load_failed", slot, url, reason }
        if (sock.connected) send(msg)
        else pendingFailures = pendingFailures.concat([msg])
    }

    // an application was started by some slot (Apps announces it; Windows.isLaunching() is the state made of it)
    signal launched(string app)
    function announceLaunch(app) { if (app) send({ cmd: "launched", app: String(app) }) }

    function send(cmd) { sock.send(cmd) }

    KvartsSocket {
        id: sock
        name: "shell"
        onConnectedChanged: {
            if (!connected || root.pendingFailures.length === 0) return
            const queued = root.pendingFailures
            root.pendingFailures = []
            for (const m of queued) sock.send(m)
        }
        onMessage: e => {
            if (e.type === "launched") { root.launched(e.app); return }
            if (e.type !== "snapshot") return
            root.output = e.output || ""    // before `popup`: the window moves while still hidden
            root.popup = e.popup || ""
            if (e.revealed !== undefined) root.revealed = Boolean(e.revealed)
        }
    }
}
