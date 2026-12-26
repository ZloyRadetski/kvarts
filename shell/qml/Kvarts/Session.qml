pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Session actions, done by kvarts-sessiond (session.sock).
Singleton {
    id: root
    readonly property bool connected: sock.connected

    // the shutdown timer: when it fires (seconds since 1970), 0 when none is set
    property real poweroffAt: 0
    // what is held back right now by a KeepAwake or a program: "", "sleep" or "screen"
    property string awake: ""
    // the user's own "keep awake" switch: "", "sleep" or "screen"; one for the whole session, needs `idle.inhibit`
    property string stayAwake: ""
    function setStayAwake(what) { send("stay_awake", { what: what || null }) }
    function send(cmd, args) { sock.send(Object.assign({ cmd }, args || {})) }
    function poweroffIn(seconds) { send("poweroff_in", { seconds: Math.round(seconds) }) }
    function cancelTimer() { send("cancel_timer") }
    // reboot into the Easy Anti-Cheat mode (CachyOS); asks for the password first
    function fortnite() { send("fortnite") }
    function lock() { send("lock") }
    function logout() { send("logout") }
    function suspend() { send("suspend") }
    function hibernate() { send("hibernate") }
    function reboot() { send("reboot") }
    function poweroff() { send("poweroff") }

    // Logout, reboot and poweroff are asked about first: `ask("reboot")`, then Shell.open("session_menu"). Every
    // shell part hears it (`asked`); the session menu puts the question.
    function ask(what) { send("ask", { what }) }
    signal asked(string what)

    KvartsSocket {
        id: sock
        name: "session"
        onMessage: e => { if (e.type === "ask") root.asked(e.what); if (e.type !== "snapshot") return; root.poweroffAt = e.poweroff_at || 0; root.awake = e.awake || ""; root.stayAwake = e.stay || "" }
    }
}
