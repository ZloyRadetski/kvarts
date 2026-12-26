pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Screen recording and instant replay, done by kvarts-recordd (record.sock). Needs the package permission "recording".
//     Capture.replay          "off", "waiting" (for a game), "locked", "starting" or "on"
//     Capture.replaySecs, replayMaxMb        how long the buffer is and the most it takes
//     Capture.filledSecs, filledMb           how full it was at the last measure()
//     Capture.setReplay(on), save(secs)      secs: 0 or nothing = the whole buffer
//     Capture.saving          a replay is being written
//     Capture.recording, elapsed             an ordinary recording and its seconds (counted only while `counting`)
//     Capture.record(target)  "region", "window", "screen", "" = ask; stop() ends it
//     Capture.pause(on), paused              leave a stretch out of the file; `elapsed` stands still
//     Capture.hasMic, muted, mute(on)        the running recording has a microphone; silence it (the setting stays)
//     Capture.what            what is recorded: { kind: "region", output, x, y, w, h } | { kind: "window", id, output } | { kind: "output", name }
//     Capture.micLive         the microphone is being recorded right now
//     Capture.encoder, last, error           "H.264 · NVENC"; the newest file; what went wrong last
//     Capture.screenshot(mode)               "region", "window", "screen" or "workspace"
//     Capture.searchImage(png)               search by this picture (Google Lens) in the default browser
//     Capture.reveal()        show the newest file in the file manager
// The settings themselves are the `record.*` keys of Config.
Singleton {
    id: root
    property var state: ({})
    readonly property bool connected: sock.connected
    readonly property string replay: state.replay || "off"
    readonly property bool replayOn: replay !== "off"
    readonly property int replaySecs: state.replay_secs || 0
    readonly property int replayMaxMb: state.replay_max_mb || 0
    readonly property int filledSecs: state.filled_secs || 0
    readonly property int filledMb: state.filled_mb || 0
    readonly property bool saving: state.saving === true
    readonly property bool recording: state.recording === true
    readonly property bool paused: (state.paused_at || 0) > 0
    readonly property bool hasMic: state.recording_mic === true
    readonly property bool muted: state.muted === true
    readonly property var what: state.recording_what || null
    readonly property bool micLive: state.mic_live === true
    readonly property string encoder: state.encoder || ""
    readonly property string last: state.last || ""
    readonly property string error: state.error || ""

    // set by what shows the time; nothing ticks otherwise
    property bool counting: false
    property int elapsed: 0
    function count() { elapsed = recording ? Math.max(0, Math.floor((state.paused_at || Date.now() / 1000) - state.recording_since)) : 0 }
    onStateChanged: count()
    Timer { interval: 1000; repeat: true; triggeredOnStart: true; running: root.counting && root.recording && !root.paused; onTriggered: root.count() }

    function send(cmd) { sock.send(cmd) }
    function setReplay(on) { send({ cmd: "replay", on: on }) }
    function save(secs) { send(secs > 0 ? { cmd: "save", secs: secs } : { cmd: "save" }) }
    function record(target) { send({ cmd: "record", target: target || "" }) }
    function stop() { send({ cmd: "stop" }) }
    function pause(on) { send({ cmd: "pause", on: on }) }
    function mute(on) { send({ cmd: "mute", on: on }) }
    function measure() { send({ cmd: "measure" }) }
    function reveal() { send({ cmd: "reveal" }) }
    function screenshot(mode) { Quickshell.execDetached(["kvarts-shot", mode || "region"]) }
    // The browser sends the picture (kvarts-wmd, search.rs). It opens the page in a window it already has, which
    // KWin does not raise by itself; a browser that was not running comes to the front on its own.
    function searchImage(png) {
        searchProc.exec({ command: ["kvarts-shot", "search", png], environment: Network.launchEnv })
    }
    Process {
        id: searchProc
        stdout: StdioCollector {
            onStreamFinished: {
                const browser = text.trim()
                if (browser !== "" && Windows.windowsOf([browser]).length > 0) Windows.show([browser], true)
            }
        }
    }
    // 75 → "1:15"
    function clock(secs) {
        const s = secs % 60, m = Math.floor(secs / 60), h = Math.floor(m / 60)
        return (h ? h + ":" + String(m % 60).padStart(2, "0") : m) + ":" + String(s).padStart(2, "0")
    }

    KvartsSocket {
        id: sock
        name: "record"
        onMessage: e => { if (e.type === "state") root.state = e.state }
        onConnectedChanged: if (!connected) root.state = ({})
    }
}
