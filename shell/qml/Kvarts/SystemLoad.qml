pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Load of the machine. It is read only while somebody shows it:
//
//   SystemLoad.watch() / SystemLoad.unwatch()   in Component.onCompleted / onDestruction
//   SystemLoad.cpu / memory / disk              0..1; disk is the one with the home folder
//   SystemLoad.memoryUsed / memoryTotal         bytes
//   SystemLoad.temperature                      of the processor, °C; 0 = no sensor
//   SystemLoad.down / up                        bytes a second through the network cards (virtual ones are not counted twice)
//   SystemLoad.uptime                           seconds
//   SystemLoad.cpuHistory / downHistory / upHistory   the last 60 readings, oldest first, one in 2 s
//   SystemLoad.speed(bytes)                     "1.4 MiB/s"
Singleton {
    id: root
    property real cpu: 0
    property real memory: 0
    property real memoryUsed: 0
    property real memoryTotal: 0
    property real disk: 0
    property real temperature: 0
    property real down: 0
    property real up: 0
    property real uptime: 0
    property var cpuHistory: []
    property var downHistory: []
    property var upHistory: []
    property int watchers: 0
    property var _before: null
    property var _netBefore: null
    function watch() { watchers++ }
    function unwatch() { watchers-- }
    function speed(b) {
        if (b < 1024) return I18n.tr("{n} B/s", { n: Math.round(b) })
        if (b < 1048576) return I18n.tr("{n} KiB/s", { n: Math.round(b / 1024) })
        return I18n.tr("{n} MiB/s", { n: (b / 1048576).toFixed(b < 104857600 ? 1 : 0) })
    }
    // after a pause the old readings say nothing about now
    onWatchersChanged: if (watchers === 0) { _before = null; _netBefore = null; cpuHistory = []; downHistory = []; upHistory = [] }
    function _push(list, v) { return list.concat([v]).slice(-60) }
    function _sample() {
        stat.reload(); mem.reload(); net.reload(); up_.reload()
        const t = (stat.text().split("\n")[0] || "").trim().split(/\s+/).slice(1, 9).map(Number)
        if (t.length === 8) {
            const all = t.reduce((a, b) => a + b, 0), idle = t[3] + t[4]
            if (_before && all > _before.all) {
                cpu = 1 - (idle - _before.idle) / (all - _before.all)
                cpuHistory = _push(cpuHistory, cpu)
            }
            _before = { all: all, idle: idle }
        }
        const field = k => Number((new RegExp(k + ":\\s+(\\d+)").exec(mem.text()) || [0, 0])[1])
        if (field("MemTotal")) {
            memoryTotal = field("MemTotal") * 1024
            memoryUsed = memoryTotal - field("MemAvailable") * 1024
            memory = memoryUsed / memoryTotal
        }
        uptime = parseFloat(up_.text()) || 0
        if (temp.path) { temp.reload(); temperature = (parseInt(temp.text()) || 0) / 1000 }

        const now = { at: Date.now(), down: 0, up: 0 }
        for (const line of net.text().split("\n")) {
            const m = /^\s*([^:\s]+):\s*(.*)$/.exec(line)
            // what goes through a tunnel or a bridge goes through a real card as well
            if (!m || /^(lo|veth|docker|br|virbr|vnet|tun|tap|wg|tailscale|zt|ppp|dummy|bond)/.test(m[1])) continue
            const f = m[2].trim().split(/\s+/).map(Number)
            now.down += f[0]; now.up += f[8]
        }
        if (_netBefore && now.at > _netBefore.at) {
            const s = (now.at - _netBefore.at) / 1000
            down = Math.max(0, now.down - _netBefore.down) / s       // a card that went away takes its count with it
            up = Math.max(0, now.up - _netBefore.up) / s
            downHistory = _push(downHistory, down); upHistory = _push(upHistory, up)
        }
        _netBefore = now
    }
    FileView { id: stat; path: "/proc/stat"; blockLoading: true; blockAllReads: true }
    FileView { id: mem; path: "/proc/meminfo"; blockLoading: true; blockAllReads: true }
    FileView { id: net; path: "/proc/net/dev"; blockLoading: true; blockAllReads: true }
    FileView { id: up_; path: "/proc/uptime"; blockLoading: true; blockAllReads: true }
    FileView { id: temp; path: ""; blockLoading: true; blockAllReads: true; printErrors: false }
    Process {
        id: df
        command: ["df", "-P", Quickshell.env("HOME")]
        stdout: StdioCollector { onStreamFinished: root.disk = (parseInt((/(\d+)%/.exec(text) || [0, 0])[1]) || 0) / 100 }
    }
    // the numbers of the sensors change from start to start, so the processor's is looked up by name
    Process {
        running: root.watchers > 0 && !temp.path
        command: ["sh", "-c", "grep -lE '^(coretemp|k10temp|zenpower|cpu_thermal)$' /sys/class/hwmon/hwmon*/name"]
        stdout: StdioCollector {
            onStreamFinished: {
                const name = text.split("\n")[0]
                if (name) temp.path = name.replace(/name$/, "temp1_input")
            }
        }
    }
    Timer { interval: 2000; repeat: true; running: root.watchers > 0; triggeredOnStart: true; onTriggered: root._sample() }
    Timer { interval: 60000; repeat: true; running: root.watchers > 0; triggeredOnStart: true; onTriggered: df.running = true }
}
