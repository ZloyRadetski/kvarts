pragma Singleton
import Quickshell
import QtQuick

// Reactive hardware & device connection events for packages (Dynamic Island / OSD / status popups).
// Lazy: nothing is tracked until at least one caller calls `Devices.watch()` (pair with `Devices.unwatch()`).
//
//   Devices.watch() / unwatch()
//   Devices.lastEvent                              { kind, ..., at } of the most recent event (or null)
//   signal powerChanged(onAC, percent, charging)   AC adapter plugged/unplugged
//   signal bluetoothChanged(address, name, connected, battery)
//   signal screenChanged(name, added)              monitor connected/disconnected
//   signal audioOutputChanged(name, description)   default output sink changed
Singleton {
    id: root

    property int watchers: 0
    property var lastEvent: null

    signal powerChanged(bool onAC, real percent, bool charging)
    signal bluetoothChanged(string address, string name, bool connected, int battery)
    signal screenChanged(string name, bool added)
    signal audioOutputChanged(string name, string description)

    function watch() {
        const wasIdle = watchers === 0
        watchers += 1
        if (wasIdle) _seedAll()
    }
    function unwatch() {
        watchers = Math.max(0, watchers - 1)
        if (watchers === 0) btSeedTimer.stop()
    }

    property bool _seededPower: false
    property bool _lastOnAC: false
    property bool _seededScreens: false
    property var _lastScreens: ({})
    property bool _seededAudio: false
    property string _lastSink: ""
    property bool _seededBt: false
    property var _lastBtConnected: ({})

    function _screenSet() {
        const out = {}
        const list = Quickshell.screens || []
        for (let i = 0; i < list.length; i++) {
            const s = list[i]
            if (s && s.name) out[s.name] = true
        }
        return out
    }

    function _defaultSink() {
        const list = Audio.sinks || []
        for (let i = 0; i < list.length; i++) {
            if (list[i] && list[i].isDefault) return list[i]
        }
        return null
    }

    function _btConnectedMap() {
        const out = {}
        const devs = (Bluetooth.state && Bluetooth.state.devices) ? Bluetooth.state.devices : []
        for (let i = 0; i < devs.length; i++) {
            const d = devs[i]
            if (d && d.connected && d.address) {
                out[d.address] = {
                    name: String(d.name || d.address),
                    battery: typeof d.battery === "number" ? d.battery : -1
                }
            }
        }
        return out
    }

    function _seedAll() {
        _lastOnAC = Power.onAC
        _seededPower = true

        _lastScreens = _screenSet()
        _seededScreens = true

        const sink = _defaultSink()
        _lastSink = sink ? String(sink.name || "") : ""
        _seededAudio = _lastSink !== ""

        _lastBtConnected = _btConnectedMap()
        if (Bluetooth.state && Bluetooth.state.available) {
            _seededBt = true
        } else {
            _seededBt = false
            Bluetooth.use()
            btSeedTimer.restart()
        }
    }

    // Give bt.sock a brief window to deliver its first snapshot before emitting connect events.
    Timer {
        id: btSeedTimer
        interval: 1500
        onTriggered: {
            if (!root._seededBt) {
                root._lastBtConnected = root._btConnectedMap()
                root._seededBt = true
            }
        }
    }

    Connections {
        target: Power
        enabled: root.watchers > 0
        function onOnACChanged() {
            const now = Power.onAC
            if (!root._seededPower) {
                root._lastOnAC = now
                root._seededPower = true
                return
            }
            if (now === root._lastOnAC) return
            root._lastOnAC = now
            root.lastEvent = {
                kind: "power",
                onAC: now,
                percent: Power.percent,
                charging: Power.charging,
                at: Date.now()
            }
            root.powerChanged(now, Power.percent, Power.charging)
        }
    }

    Connections {
        target: Quickshell
        enabled: root.watchers > 0
        function onScreensChanged() {
            const cur = root._screenSet()
            if (!root._seededScreens) {
                root._lastScreens = cur
                root._seededScreens = true
                return
            }
            const prev = root._lastScreens
            root._lastScreens = cur
            for (const name in cur) {
                if (!prev[name]) {
                    root.lastEvent = { kind: "screen", name: name, added: true, at: Date.now() }
                    root.screenChanged(name, true)
                }
            }
            for (const name in prev) {
                if (!cur[name]) {
                    root.lastEvent = { kind: "screen", name: name, added: false, at: Date.now() }
                    root.screenChanged(name, false)
                }
            }
        }
    }

    Connections {
        target: Audio
        enabled: root.watchers > 0
        function onSinksChanged() {
            const sink = root._defaultSink()
            const name = sink ? String(sink.name || "") : ""
            if (!name) return
            if (!root._seededAudio) {
                root._lastSink = name
                root._seededAudio = true
                return
            }
            if (name === root._lastSink) return
            root._lastSink = name
            const desc = String(sink.description || name)
            root.lastEvent = { kind: "audio", name: name, description: desc, at: Date.now() }
            root.audioOutputChanged(name, desc)
        }
    }

    Connections {
        target: Bluetooth
        enabled: root.watchers > 0
        function onStateChanged() {
            const cur = root._btConnectedMap()
            if (!root._seededBt) {
                root._lastBtConnected = cur
                if (Bluetooth.state && Bluetooth.state.available) root._seededBt = true
                return
            }
            const prev = root._lastBtConnected
            root._lastBtConnected = cur
            for (const addr in cur) {
                if (!prev[addr]) {
                    const d = cur[addr]
                    root.lastEvent = {
                        kind: "bluetooth",
                        address: addr,
                        name: d.name,
                        connected: true,
                        battery: d.battery,
                        at: Date.now()
                    }
                    root.bluetoothChanged(addr, d.name, true, d.battery)
                }
            }
            for (const addr in prev) {
                if (!cur[addr]) {
                    const d = prev[addr]
                    root.lastEvent = {
                        kind: "bluetooth",
                        address: addr,
                        name: d.name,
                        connected: false,
                        battery: d.battery,
                        at: Date.now()
                    }
                    root.bluetoothChanged(addr, d.name, false, d.battery)
                }
            }
        }
    }
}
