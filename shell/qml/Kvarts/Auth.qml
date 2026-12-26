pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The password a program asks for to do something as root. The session's polkit agent is kvarts-authd; this is
// its client, and a `polkit` package only draws it (packages/polkit/README.md):
//   Auth.active        a request is waiting
//   Auth.message       what is asked, in the program's words; Auth.action = the polkit action id, Auth.icon
//   Auth.user          who the password is of; Auth.users = their names, Auth.selectUser(i)
//   Auth.prompt        the label of the field; Auth.secret = hide what is typed
//   Auth.waiting       an answer is wanted now (false while the last one is checked)
//   Auth.failed        the last answer was wrong; Auth.info = what the system added ("" = nothing)
//   Auth.submit(text), Auth.cancel()
// Only the process of the `polkit` slot connects (authd refuses the others).
Singleton {
    id: root
    readonly property bool host: ("," + (Quickshell.env("KVARTS_SLOT") || "all") + ",").match(/,(polkit|all),/) !== null

    property var request: null
    readonly property bool active: request !== null
    readonly property int id: request ? request.id : 0
    readonly property string message: request ? request.message : ""
    readonly property string action: request ? request.action : ""
    readonly property string icon: request ? request.icon : ""
    readonly property var users: request ? request.users : []
    readonly property string user: request ? request.users[request.user] : ""
    readonly property string prompt: request ? request.prompt : ""
    readonly property bool secret: request ? request.secret : true
    readonly property bool waiting: request ? request.waiting : false
    readonly property bool failed: request ? request.failed : false
    readonly property string info: request ? request.info : ""

    function send(o) { sock.send(o) }
    function selectUser(i) { if (request) send({ cmd: "select_user", id: request.id, user: i }) }
    function submit(text) { if (waiting) send({ cmd: "submit", id: request.id, text: text }) }
    function cancel() { if (request) send({ cmd: "cancel", id: request.id }) }

    KvartsSocket {
        id: sock
        name: "auth"
        wanted: root.host
        onConnectedChanged: if (!connected) root.request = null
        onMessage: e => { if (e.type === "snapshot") root.request = e.request }
    }
}
