pragma Singleton
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import QtQuick

// Sound output (the default speaker/headphones). The whole API for packages:
//
//   Audio.available                  false when there is no output device (hide the widget then)
//   Audio.volume                     0..1 of the default output
//   Audio.muted                      bool
//   Audio.setVolume(v)               v in 0..1 (clamped)
//   Audio.changeVolume(delta)        relative, e.g. +0.05
//   Audio.toggleMute()
//   Audio.sinks                      [{ name, description, isDefault }] all outputs
//   Audio.setDefaultSink(name)       make an output the default
//   Audio.sources, setDefaultSource(name), micAvailable, micVolume, micMuted, setMicVolume(v), toggleMicMute()
//   Audio.streams                    what is playing: [{ id, name, icon, volume, muted }]
//   Audio.setStreamVolume(id, v), Audio.toggleStreamMute(id)
//   Audio.changeAppVolume(pids, names, delta)   all streams of one program (found by process id, or by a name:
//                                    binary, application or icon); returns the new volume 0..1, -1 if it plays nothing
//   Audio.equalizer                  { on, preset, presets: [{ id, name }] } as of the last refreshEqualizer()
//   Audio.refreshEqualizer(), setEqualizer(on), setEqualizerPreset(id), openEqualizer()
//   Audio.icon                       freedesktop icon name for the current state ("audio-volume-high-symbolic" …)
//
// Today this wraps PipeWire; packages only see this surface.
Singleton {
    id: root
    readonly property var _sink: Pipewire.defaultAudioSink
    PwObjectTracker { objects: Pipewire.defaultAudioSink ? [Pipewire.defaultAudioSink] : [] }

    readonly property bool available: _sink !== null && _sink !== undefined
    readonly property real volume: _sink && _sink.audio ? _sink.audio.volume : 0
    readonly property bool muted: _sink && _sink.audio ? _sink.audio.muted : false
    readonly property string icon: muted || volume <= 0 ? "audio-volume-muted-symbolic"
        : volume < 0.34 ? "audio-volume-low-symbolic" : volume < 0.67 ? "audio-volume-medium-symbolic" : "audio-volume-high-symbolic"

    function nodes(type) { return (Pipewire.nodes && Pipewire.nodes.values) ? Pipewire.nodes.values.filter(n => n && n.type === type) : [] }
    function label(n) { return n.description || n.nickname || n.name }
    // the equalizer is a filter in front of a device, not a device to choose
    readonly property var sinks: nodes(PwNodeType.AudioSink).filter(n => n.name !== "kvarts-equalizer").map(n => ({ name: n.name, description: label(n), isDefault: n === Pipewire.defaultAudioSink }))
    // the equalizer: a program of its own (kvarts-equalizer), asked when somebody looks
    property var equalizer: ({ on: false, preset: "", presets: [] })
    function refreshEqualizer() { equalizerStatus.running = true }
    function setEqualizer(on) { changeEqualizer([on ? "on" : "off"]) }
    function setEqualizerPreset(id) { changeEqualizer(["preset", String(id)]) }
    function openEqualizer() { Quickshell.execDetached(["kvarts-equalizer"]) }
    function changeEqualizer(args) { equalizerChange.exec(["kvarts-equalizer"].concat(args)) }
    Process {
        id: equalizerStatus
        command: ["kvarts-equalizer", "status"]
        stdout: StdioCollector { onStreamFinished: { try { root.equalizer = JSON.parse(text) } catch (e) {} } }
    }
    Process { id: equalizerChange; onExited: root.refreshEqualizer() }
    readonly property var sources: nodes(PwNodeType.AudioSource).map(n => ({ name: n.name, description: label(n), isDefault: n === Pipewire.defaultAudioSource }))
    readonly property var streams: nodes(PwNodeType.AudioOutStream).filter(n => n.audio).map(n => ({
        id: n.id,
        name: [(n.properties && n.properties["application.name"]) || label(n), (n.properties && n.properties["media.name"]) || ""].filter(s => !!s).join(" — "),
        icon: (n.properties && (n.properties["application.icon-name"] || n.properties["application.process.binary"])) || "",
        volume: n.audio.volume, muted: n.audio.muted }))
    // volume, mute and properties of a node are known only while it is tracked
    PwObjectTracker {
        objects: {
            const vals = (Pipewire && Pipewire.nodes && Pipewire.nodes.values) ? Pipewire.nodes.values : []
            return vals.filter(n => n && (
                n.type === PwNodeType.AudioSink
                || n.type === PwNodeType.AudioSource
                || n.type === PwNodeType.AudioOutStream
                || n.type === PwNodeType.AudioInStream
                || n.type === PwNodeType.VideoSource
            ))
        }
    }

    // Who captures a real microphone (what a loudspeaker plays does not count) or a camera of PipeWire, one entry per
    // program and device: [{ app, name, device }]. `app` finds the program (Apps.find), `name` is what it calls itself.
    // Programs that open a camera past PipeWire are not here: ask `Privacy`, it has both.
    readonly property var _links: (Pipewire.links && Pipewire.links.values) ? Pipewire.links.values.filter(l => l && l.source && l.target) : []
    readonly property var _micLinks: _links.filter(l => l.source.type === PwNodeType.AudioSource && l.target.type === PwNodeType.AudioInStream)
    readonly property var _camLinks: _links.filter(l => {
        if (l.source.type !== PwNodeType.VideoSource || !l.target.isStream) return false
        const name = String(l.source.name || "").toLowerCase()
        const desc = String((l.source.properties && l.source.properties["node.description"]) || "").toLowerCase()
        return name.indexOf("kwin") < 0 && name.indexOf("screencast") < 0 && desc.indexOf("screen") < 0
    })
    PwObjectTracker { objects: root._camLinks.map(l => l.target) }
    readonly property var micUsers: users(_micLinks)
    readonly property var cameraUsers: users(_camLinks)
    readonly property bool micInUse: _micLinks.length > 0
    readonly property bool cameraInUse: _camLinks.length > 0
    function users(links) {
        const seen = {}, out = []
        for (const l of links) {
            const p = l.target.properties || {}
            const u = { app: p["pipewire.access.portal.app_id"] || p["application.id"] || p["application.process.binary"] || l.target.name || "",
                        name: p["application.name"] || l.target.name || "", device: label(l.source) }
            const key = u.app + "\n" + u.device
            if (!seen[key]) { seen[key] = true; out.push(u) }
        }
        return out
    }

    readonly property var _source: Pipewire.defaultAudioSource
    readonly property bool micAvailable: _source !== null && _source !== undefined
    readonly property real micVolume: _source && _source.audio ? _source.audio.volume : 0
    readonly property bool micMuted: _source && _source.audio ? _source.audio.muted : false
    function setMicVolume(v) { if (_source && _source.audio) _source.audio.volume = Math.max(0, Math.min(1, v)) }
    function toggleMicMute() { if (_source && _source.audio) _source.audio.muted = !_source.audio.muted }
    function stream(id) { const n = Pipewire.nodes.values.find(n => n.id === id); return n && n.audio ? n.audio : null }
    function changeAppVolume(pids, names, delta) {
        const norm = x => String(x || "").toLowerCase().replace(/\.desktop$/, "")
        // a launcher that starts other programs names nobody
        const generic = ["", "env", "sh", "bash", "flatpak", "electron", "python", "python3", "java"]
        const want = names.map(norm).filter(n => generic.indexOf(n) < 0)
        const mine = nodes(PwNodeType.AudioOutStream).filter(n => {
            if (!n.audio || !n.properties) return false
            const p = n.properties
            return pids.indexOf(Number(p["application.process.id"])) >= 0
                || ["application.process.binary", "application.name", "application.icon-name", "pipewire.access.portal.app_id"]
                    .some(k => want.indexOf(norm(p[k])) >= 0)
        })
        if (!mine.length) return -1
        // the loudest one leads: its streams stay together
        const v = Math.max(0, Math.min(1, Math.max.apply(null, mine.map(n => n.audio.volume)) + delta))
        for (const n of mine) { n.audio.volume = v; if (delta > 0) n.audio.muted = false }
        return v
    }
    function setStreamVolume(id, v) { const a = stream(id); if (a) a.volume = Math.max(0, Math.min(1, v)) }
    function toggleStreamMute(id) { const a = stream(id); if (a) a.muted = !a.muted }

    function setVolume(v) { if (_sink && _sink.audio) _sink.audio.volume = Math.max(0, Math.min(1.0, v)) }
    function changeVolume(d) { setVolume(volume + d) }
    function toggleMute() { if (_sink && _sink.audio) _sink.audio.muted = !_sink.audio.muted }
    function setDefaultSink(name) {
        const n = nodes(PwNodeType.AudioSink).find(n => n.name === name); if (n) Pipewire.preferredDefaultAudioSink = n
    }
    function setDefaultSource(name) { const n = nodes(PwNodeType.AudioSource).find(n => n.name === name); if (n) Pipewire.preferredDefaultAudioSource = n }
}
