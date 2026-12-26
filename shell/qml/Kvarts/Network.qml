pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The network, done by kvarts-netd: the system proxy (net.sock) and NetworkManager (nm.sock). Proxy settings live in the
// profile (`proxy.*`, Settings → Proxy), so configd stays the store of truth; this object reads netd's state and asks it to check.
//   Network.proxy.mode        "off" | "manual" | "pac" (what the profile says)
//   Network.proxy.enabled     is a proxy in force (a mode other than off and something to connect to)
//   Network.proxy.configured  is there anything set up (a server or a script), even while the mode is off
//   Network.proxy.summary     "host:port" of the proxy (no login), or the script address
//   Network.proxy.lastCheck   null, or { ok, ip, error, at } of the last check
//   Network.proxy.check()     test the proxy now (the answer arrives in lastCheck)
//   Network.proxy.setEnabled(on)   on = the manual servers (or the script), off = mode "off"; with nothing set up it opens Settings
//   Network.launchEnv         the variables a program started now should get (null = remove): Apps.run passes it on
//   Network.use()             call once to start receiving Network.state
//   Network.state             { available, wifi, wifi_enabled, airplane, links, networks, error, error_ssid, share }
//                             links: what is up, networks: what is in reach (the fields are in kvarts-proto, NmState)
//   Network.watch()           say it every 2 s while a menu is open: read often and look for networks
//   Network.setWifi(on), setAirplane(on), setHotspot(on), connectTo(ssid, device, password), activate(key), disconnect(id), forget(ssid)
//   Network.share(ssid)       puts the QR code of a saved network into state.share; "" removes it
Singleton {
    id: root
    readonly property bool connected: sock.connected
    property var launchEnv: ({})

    readonly property QtObject proxy: QtObject {
        property string mode: "off"
        property bool enabled: false
        property string summary: ""
        property var lastCheck: null
        readonly property bool configured: {
            const g = k => String(Config.get(k, "")).trim()
            return g("proxy.http.host") !== "" || g("proxy.https.host") !== "" || g("proxy.socks.host") !== "" || g("proxy.pac_url") !== ""
        }

        function check() { root.send({ cmd: "check" }) }
        function setEnabled(on) {
            if (!on) { Config.set("proxy.mode", "off"); return }
            if (!configured) { Shell.openSettings("proxy"); return }
            const manual = ["http", "https", "socks"].some(k => String(Config.get("proxy." + k + ".host", "")).trim() !== "")
            Config.set("proxy.mode", manual ? "manual" : "pac")
        }
    }

    property var state: ({ available: false, wifi: false, wifi_enabled: false, airplane: false, links: [], networks: [], error: "", error_ssid: "", share: null })
    property bool wanted: false
    function use() { wanted = true }
    function ask(cmd) { nm.send(cmd) }
    function watch() { ask({ cmd: "watch" }) }
    function setWifi(on) { ask({ cmd: "wifi", on: on }) }
    function setAirplane(on) { ask({ cmd: "airplane", on: on }) }
    function setHotspot(on) { ask({ cmd: "hotspot", on: on }) }
    function connectTo(ssid, device, password) {
        // the failure of the last try must not be read as this one's
        if (state.error !== "") state = Object.assign({}, state, { error: "", error_ssid: "" })
        ask({ cmd: "connect", ssid: ssid, device: device, password: password || null })
    }
    function disconnect(id) { ask({ cmd: "disconnect", id: id }) }
    function activate(key) { ask({ cmd: "activate", id: key }) }
    function forget(ssid) { ask({ cmd: "forget", ssid: ssid }) }
    function share(ssid) { ask({ cmd: "share", ssid: ssid }) }

    KvartsSocket {
        id: nm
        name: "nm"
        wanted: root.wanted
        onMessage: e => { if (e.type === "snapshot") root.state = e.state }
    }

    function send(cmd) { sock.send(cmd) }

    KvartsSocket {
        id: sock
        name: "net"
        onMessage: e => {
            if (e.type !== "snapshot") return
            root.proxy.mode = e.mode
            root.proxy.enabled = e.active
            root.proxy.summary = e.summary
            root.proxy.lastCheck = e.last_check || null
            root.launchEnv = e.env || ({})
        }
    }
}
