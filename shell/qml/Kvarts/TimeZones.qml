pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The time somewhere else: QML has no time zones, so `kvarts-ctl zones` reads the offsets from the system.
//   TimeZones.time(zone, now)   a Date that reads as the clock there; null until known and for an unknown zone
//   TimeZones.offset(zone)      seconds east of UTC, null likewise (answers arrive later: bind to them)
//   TimeZones.city(zone)        "America/New_York" -> "New York"
//   TimeZones.system            the zone of the computer ("" until known); TimeZones.look() reads it again
//   TimeZones.place(zone)       [latitude, longitude] of the zone's city, null for an unknown one
//   TimeZones.load(); .all      every zone as { id, offset }, for a chooser
// Offsets are asked again at each quarter hour, when some zone may have moved its clocks.
Singleton {
    id: root
    property var offsets: ({})       // zone -> seconds (null = no such zone)
    property var all: []
    property var queue: []
    property var running: []
    property string system: ""
    // zone -> [latitude, longitude], read at the first question and filled in place: a new object would re-run the asking binding
    readonly property var cache: ({ places: null })

    function look() { link.running = true }
    function place(zone) {
        if (!cache.places) cache.places = readPlaces(zoneTable.text())
        return cache.places[zone] || null
    }
    // the list that comes with the system's time zones: "RU<tab>+5545+03735<tab>Europe/Moscow"
    function readPlaces(text) {
        const out = {}
        // ±DDMM, ±DDDMM, ±DDMMSS or ±DDDMMSS: two digits of degrees in the first and third
        const part = s => {
            const deg = s.length === 5 || s.length === 7 ? 2 : 3
            const v = Number(s.substr(1, deg)) + Number(s.substr(1 + deg, 2)) / 60
            return s[0] === "-" ? -v : v
        }
        for (const line of text.split("\n")) {
            const f = line.split("\t"), at = f.length > 2 && line[0] !== "#" ? f[1].match(/^([+-]\d+)([+-]\d+)$/) : null
            if (at) out[f[2]] = [part(at[1]), part(at[2])]
        }
        return out
    }

    function offset(zone) {
        if (!zone) return null
        if (offsets[zone] !== undefined) return offsets[zone]
        ask(zone)
        return null
    }
    function time(zone, now) {
        const o = offset(zone)
        return o === null ? null : new Date(now.getTime() + (o + now.getTimezoneOffset() * 60) * 1000)
    }
    function city(zone) { return String(zone).slice(String(zone).lastIndexOf("/") + 1).replace(/_/g, " ") }
    // "UTC+5:30"
    function label(seconds) {
        const m = Math.abs(seconds) / 60
        return "UTC" + (seconds < 0 ? "−" : "+") + Math.floor(m / 60) + (m % 60 ? ":" + String(m % 60).padStart(2, "0") : "")
    }
    function load() { lister.running = true }

    function ask(zone) {
        if (queue.indexOf(zone) >= 0 || running.indexOf(zone) >= 0) return
        // in place, as in Icons: a new list would re-run the binding that asked
        queue.push(zone)
        batch.restart()
    }
    function parse(text) {
        return text.split("\n").filter(l => l.indexOf("\t") > 0).map(l => ({ id: l.slice(0, l.indexOf("\t")), offset: Number(l.slice(l.indexOf("\t") + 1)) }))
    }

    Timer { id: batch; interval: 40; onTriggered: if (!proc.running && root.queue.length) { root.running = root.queue; root.queue = []; proc.running = true } }
    Process {
        id: proc
        command: ["kvarts-ctl", "zones"].concat(root.running)
        stdout: StdioCollector {
            onStreamFinished: {
                const o = Object.assign({}, root.offsets)
                for (const z of root.running) o[z] = null
                for (const z of root.parse(text)) o[z.id] = z.offset
                root.offsets = o
            }
        }
        onRunningChanged: if (!running) { root.running = []; if (root.queue.length) batch.restart() }
    }
    FileView { id: zoneTable; path: "/usr/share/zoneinfo/zone.tab"; preload: false; blockLoading: true; printErrors: false }
    Process {
        id: link
        running: true
        command: ["readlink", "/etc/localtime"]
        stdout: SplitParser { onRead: line => root.system = line.split("zoneinfo/")[1] || "" }
    }
    Process {
        id: lister
        command: ["kvarts-ctl", "zones", "--list"]
        stdout: StdioCollector { onStreamFinished: root.all = root.parse(text) }
    }
    // the next quarter hour, and a second for the clock to be past it
    Timer {
        function next() { return 900000 - Date.now() % 900000 + 1000 }
        interval: next(); repeat: true
        running: Object.keys(root.offsets).length > 0
        onTriggered: { interval = next(); for (const z in root.offsets) root.ask(z) }
    }
}
