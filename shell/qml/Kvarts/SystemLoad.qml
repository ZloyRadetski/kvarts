pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Load of the machine. It is read only while somebody shows it:
//
//   SystemLoad.watch() / SystemLoad.unwatch()   in Component.onCompleted / onDestruction
//   SystemLoad.cpu / memory / disk / gpu        0..1; disk is the one with the home folder
//   SystemLoad.memoryUsed / memoryTotal         bytes
//   SystemLoad.gpuMem / gpuMemUsed / gpuMemTotal  0..1 and bytes
//   SystemLoad.gpuName / gpuTemp / gpuFanPercent  GPU model, °C (0 = no sensor), % (when available)
//   SystemLoad.temperature                      of the processor, °C; 0 = no sensor
//   SystemLoad.fanRpm / fans                    highest active fan RPM (0 = no sensor) and [{ name, rpm }]
//   SystemLoad.down / up                        bytes a second through the network cards (virtual ones are not counted twice)
//   SystemLoad.uptime                           seconds
//   SystemLoad.cpuHistory / gpuHistory / downHistory / upHistory   the last 60 readings, oldest first, one in 2 s
//   SystemLoad.speed(bytes)                     "1.4 MiB/s"
Singleton {
    id: root
    property real cpu: 0
    property real memory: 0
    property real memoryUsed: 0
    property real memoryTotal: 0
    property real disk: 0
    property real temperature: 0
    property real gpu: 0
    property real gpuTemp: 0
    property real gpuMem: 0
    property real gpuMemUsed: 0
    property real gpuMemTotal: 0
    property string gpuName: ""
    property int gpuFanPercent: 0
    property int fanRpm: 0
    property var fans: []
    property real down: 0
    property real up: 0
    property real uptime: 0
    property var cpuHistory: []
    property var gpuHistory: []
    property var downHistory: []
    property var upHistory: []
    property int watchers: 0
    property var _before: null
    property var _netBefore: null
    property bool _probed: false
    property bool _hasNvidia: false
    property var _fanSensors: []      // [{ name, path }]
    function watch() { watchers++ }
    function unwatch() { watchers = Math.max(0, watchers - 1) }
    function speed(b) {
        if (b < 1024) return I18n.tr("{n} B/s", { n: Math.round(b) })
        if (b < 1048576) return I18n.tr("{n} KiB/s", { n: Math.round(b / 1024) })
        return I18n.tr("{n} MiB/s", { n: (b / 1048576).toFixed(b < 104857600 ? 1 : 0) })
    }
    // after a pause the old readings say nothing about now
    onWatchersChanged: if (watchers === 0) { _before = null; _netBefore = null; cpuHistory = []; gpuHistory = []; downHistory = []; upHistory = [] }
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

        // DRM/sysfs GPU metrics (AMD amdgpu, Intel, nouveau): pure file reads, zero subprocesses
        if (gpuBusy.path) {
            gpuBusy.reload()
            const pct = parseFloat(gpuBusy.text())
            if (!isNaN(pct)) {
                gpu = Math.max(0, Math.min(1, pct / 100))
                gpuHistory = _push(gpuHistory, gpu)
            }
        }
        if (gpuVramTotal.path && gpuVramUsed.path) {
            gpuVramTotal.reload(); gpuVramUsed.reload()
            const tot = parseFloat(gpuVramTotal.text()) || 0
            const used = parseFloat(gpuVramUsed.text()) || 0
            if (tot > 0) {
                gpuMemTotal = tot
                gpuMemUsed = used
                gpuMem = Math.max(0, Math.min(1, used / tot))
            }
        }
        if (gpuTempFile.path) {
            gpuTempFile.reload()
            gpuTemp = (parseInt(gpuTempFile.text()) || 0) / 1000
        }
        if (!gpuBusy.path && _hasNvidia && !nvidiaProc.running) {
            nvidiaProc.running = true
        }
        if (_fanSensors.length > 0 && !fansProc.running) {
            fansProc.running = true
        }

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
    FileView { id: gpuBusy; path: ""; blockLoading: true; blockAllReads: true; printErrors: false }
    FileView { id: gpuVramUsed; path: ""; blockLoading: true; blockAllReads: true; printErrors: false }
    FileView { id: gpuVramTotal; path: ""; blockLoading: true; blockAllReads: true; printErrors: false }
    FileView { id: gpuTempFile; path: ""; blockLoading: true; blockAllReads: true; printErrors: false }

    Process {
        id: df
        command: ["df", "-P", Quickshell.env("HOME")]
        stdout: StdioCollector { onStreamFinished: root.disk = (parseInt((/(\d+)%/.exec(text) || [0, 0])[1]) || 0) / 100 }
    }
    // one-shot sensor discovery when first watched: CPU temp, DRM GPU sysfs, NVIDIA fallback, hwmon fans
    Process {
        id: probeProc
        running: root.watchers > 0 && !root._probed
        command: [
            "sh", "-c",
            "for f in /sys/class/hwmon/hwmon*/name; do [ -r \"$f\" ] || continue; n=$(cat \"$f\" 2>/dev/null); d=$(dirname \"$f\"); " +
            "case \"$n\" in coretemp|k10temp|zenpower|cpu_thermal) [ -r \"$d/temp1_input\" ] && echo \"CPU_TEMP:$d/temp1_input\";; " +
            "amdgpu|nouveau|i915|xe) [ -r \"$d/temp1_input\" ] && echo \"GPU_TEMP:$d/temp1_input\";; esac; " +
            "for fan in \"$d\"/fan*_input; do [ -r \"$fan\" ] || continue; lbl=\"${fan%_input}_label\"; " +
            "fn=$([ -r \"$lbl\" ] && cat \"$lbl\" 2>/dev/null || basename \"$fan\" _input); echo \"FAN:$n/$fn:$fan\"; done; done; " +
            "for c in /sys/class/drm/card*/device; do " +
            "[ -r \"$c/gpu_busy_percent\" ] && echo \"GPU_BUSY:$c/gpu_busy_percent\"; " +
            "[ -r \"$c/mem_info_vram_used\" ] && echo \"GPU_VRAM_USED:$c/mem_info_vram_used\"; " +
            "[ -r \"$c/mem_info_vram_total\" ] && echo \"GPU_VRAM_TOTAL:$c/mem_info_vram_total\"; " +
            "[ -r \"$c/product_name\" ] && echo \"GPU_NAME:$(cat \"$c/product_name\" 2>/dev/null)\"; done; " +
            "command -v nvidia-smi >/dev/null 2>&1 && echo \"NVIDIA:1\""
        ]
        stdout: StdioCollector {
            onStreamFinished: {
                root._probed = true
                const foundFans = []
                for (const line of text.split("\n")) {
                    if (!line) continue
                    if (line.startsWith("CPU_TEMP:") && !temp.path) temp.path = line.slice(9).trim()
                    else if (line.startsWith("GPU_BUSY:") && !gpuBusy.path) gpuBusy.path = line.slice(9).trim()
                    else if (line.startsWith("GPU_VRAM_USED:") && !gpuVramUsed.path) gpuVramUsed.path = line.slice(14).trim()
                    else if (line.startsWith("GPU_VRAM_TOTAL:") && !gpuVramTotal.path) gpuVramTotal.path = line.slice(15).trim()
                    else if (line.startsWith("GPU_TEMP:") && !gpuTempFile.path) gpuTempFile.path = line.slice(9).trim()
                    else if (line.startsWith("GPU_NAME:") && !root.gpuName) root.gpuName = line.slice(9).trim()
                    else if (line.startsWith("NVIDIA:1")) root._hasNvidia = true
                    else if (line.startsWith("FAN:")) {
                        const rest = line.slice(4)
                        const idx = rest.lastIndexOf(":")
                        if (idx > 0) foundFans.push({ name: rest.slice(0, idx), path: rest.slice(idx + 1).trim() })
                    }
                }
                root._fanSensors = foundFans
                if (root.watchers > 0) root._sample()
            }
        }
    }
    Process {
        id: nvidiaProc
        command: ["nvidia-smi", "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu,fan.speed,name", "--format=csv,noheader,nounits"]
        stdout: StdioCollector {
            onStreamFinished: {
                const line = text.trim().split("\n")[0] || ""
                if (!line) return
                const p = line.split(",").map(s => s.trim())
                if (p.length < 6) return
                const util = parseFloat(p[0])
                if (!isNaN(util)) {
                    root.gpu = Math.max(0, Math.min(1, util / 100))
                    root.gpuHistory = root._push(root.gpuHistory, root.gpu)
                }
                const usedMib = parseFloat(p[1]), totMib = parseFloat(p[2])
                if (!isNaN(usedMib) && !isNaN(totMib) && totMib > 0) {
                    root.gpuMemUsed = usedMib * 1048576
                    root.gpuMemTotal = totMib * 1048576
                    root.gpuMem = Math.max(0, Math.min(1, usedMib / totMib))
                }
                const gt = parseFloat(p[3])
                if (!isNaN(gt)) root.gpuTemp = gt
                const gf = parseInt(p[4])
                if (!isNaN(gf)) root.gpuFanPercent = Math.max(0, Math.min(100, gf))
                if (p[5]) root.gpuName = p[5]
            }
        }
    }
    Process {
        id: fansProc
        command: ["sh", "-c", "for p in \"$@\"; do cat \"$p\" 2>/dev/null || echo 0; done", "--"].concat(root._fanSensors.map(f => f.path))
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.split("\n")
                const list = []
                let peak = 0
                for (let i = 0; i < root._fanSensors.length; i++) {
                    const rpm = parseInt(lines[i]) || 0
                    list.push({ name: root._fanSensors[i].name, rpm: rpm })
                    if (rpm > peak) peak = rpm
                }
                root.fans = list
                root.fanRpm = peak
            }
        }
    }
    Timer { interval: 2000; repeat: true; running: root.watchers > 0; triggeredOnStart: true; onTriggered: root._sample() }
    Timer { interval: 60000; repeat: true; running: root.watchers > 0; triggeredOnStart: true; onTriggered: df.running = true }
}
