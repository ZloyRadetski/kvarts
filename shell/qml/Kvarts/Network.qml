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
//   Network.fetch(url[, opts], cb)  controlled HTTP(S) GET via kvarts-netd (requires `net.internet` permission);
//                             honors the system proxy; opts = { headers, cache, maxBytes };
//                             cb({ ok, status, body, json, contentType, error })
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

    // Controlled HTTP(S) GET client (`net.internet` permission, routed through kvarts-netd + active proxy)
    property int _reqSeq: 0
    property var _pending: ({})
    property var _queuedFetch: []

    function fetch(url, optsOrCb, maybeCb) {
        const opts = typeof optsOrCb === "function" ? ({}) : (optsOrCb || ({}))
        const cb = typeof optsOrCb === "function" ? optsOrCb : maybeCb
        const id = "http-" + (++_reqSeq) + "-" + Date.now()
        const hdrs = []
        if (Array.isArray(opts.headers)) {
            for (const h of opts.headers) if (Array.isArray(h) && h.length >= 2) hdrs.push([String(h[0]), String(h[1])])
        } else if (opts.headers && typeof opts.headers === "object") {
            for (const k in opts.headers) hdrs.push([String(k), String(opts.headers[k])])
        }
        const msg = {
            cmd: "http_fetch",
            id: id,
            url: String(url || ""),
            headers: hdrs,
            cache_secs: Math.max(0, Math.min(3600, Math.round(Number(opts.cache || 0)))),
            max_bytes: Math.max(0, Math.round(Number(opts.maxBytes || 0)))
        }
        if (typeof cb === "function") {
            _pending[id] = { cb: cb, at: Date.now() }
            fetchSweep.running = true
        }
        if (sock.connected) sock.send(msg)
        else _queuedFetch = _queuedFetch.concat([msg])
        return id
    }

    Timer {
        id: fetchSweep
        interval: 2000
        repeat: true
        running: false
        onTriggered: {
            const now = Date.now()
            let left = 0
            for (const id in root._pending) {
                if (now - root._pending[id].at > 20000) {
                    const cb = root._pending[id].cb
                    delete root._pending[id]
                    try { cb({ ok: false, status: 0, body: "", json: null, contentType: "", error: "timed out or permission denied" }) } catch (e) { console.warn("Network.fetch:", e) }
                } else {
                    left++
                }
            }
            if (left === 0) fetchSweep.running = false
        }
    }

    KvartsSocket {
        id: sock
        name: "net"
        onConnectedChanged: {
            if (!connected || root._queuedFetch.length === 0) return
            const q = root._queuedFetch
            root._queuedFetch = []
            for (const m of q) sock.send(m)
        }
        onMessage: e => {
            if (e.type === "http_response") {
                const entry = root._pending[e.id]
                if (!entry) return
                delete root._pending[e.id]
                let parsed = null
                if (e.body && (String(e.content_type || "").indexOf("json") >= 0 || e.body.trim().startsWith("{") || e.body.trim().startsWith("["))) {
                    try { parsed = JSON.parse(e.body) } catch (_) {}
                }
                try {
                    entry.cb({
                        ok: Boolean(e.ok),
                        status: Number(e.status) || 0,
                        body: e.body || "",
                        json: parsed,
                        contentType: e.content_type || "",
                        error: e.error || ""
                    })
                } catch (err) { console.warn("Network.fetch:", err) }
                return
            }
            if (e.type !== "snapshot") return
            root.proxy.mode = e.mode
            root.proxy.enabled = e.active
            root.proxy.summary = e.summary
            root.proxy.lastCheck = e.last_check || null
            root.launchEnv = e.env || ({})
        }
    }
}
