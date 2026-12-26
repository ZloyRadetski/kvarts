pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Bluetooth, done by kvarts-netd over BlueZ (bt.sock).
//   Bluetooth.use()            call once to start receiving Bluetooth.state
//   Bluetooth.state            { available, powered, scanning, devices, ask, error, error_name }
//                              devices: connected, then paired, then found (the fields are in kvarts-proto, BtDevice)
//                              ask: what a pairing waits for, or null: { address, name, kind, code }
//   Bluetooth.watch()          say it every 2 s while a menu is open
//   Bluetooth.setPowered(on), scan(on), connectTo(address), disconnect(address), forget(address)
//   Bluetooth.answer(ok, code) the answer to state.ask ("pin" and "passkey" want the code)
Singleton {
    id: root
    property var state: ({ available: false, powered: false, scanning: false, devices: [], ask: null, error: "", error_name: "" })
    property bool wanted: false
    function use() { wanted = true }
    function send(cmd) { sock.send(cmd) }
    function watch() { send({ cmd: "watch" }) }
    function setPowered(on) { send({ cmd: "power", on: on }) }
    function scan(on) { send({ cmd: "scan", on: on }) }
    function connectTo(address) { send({ cmd: "connect", address: address }) }
    function disconnect(address) { send({ cmd: "disconnect", address: address }) }
    function forget(address) { send({ cmd: "forget", address: address }) }
    function answer(ok, code) { send({ cmd: "answer", ok: ok, code: code || "" }) }

    KvartsSocket {
        id: sock
        name: "bt"
        wanted: root.wanted
        onMessage: e => { if (e.type === "snapshot") root.state = e.state }
    }
}
