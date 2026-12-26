pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// The spectrum of what the system plays (every program, whichever output). It is listened to only while somebody
// shows it:
//
//   Spectrum.watch() / Spectrum.unwatch()   in Component.onCompleted / onDestruction
//   Spectrum.bands                          64 levels 0..1, low tones first (log scale, 40 Hz to 16 kHz); all 0 in silence
//   Spectrum.peak                           loudest sample of the last frame, 0..1
//   Spectrum.active                         something is playing
//   Spectrum.resample(n)                    the bands as n levels (the loudest of the bands that fall into each)
//
// The work is done by `kvarts-spectrum` (about 30 frames a second); needs the "audio.listen" permission.
Singleton {
    id: root
    readonly property int count: 64
    property var bands: new Array(64).fill(0)
    property real peak: 0
    property bool active: false
    property int watchers: 0
    property double _last: 0
    function watch() { watchers++ }
    function unwatch() { watchers = Math.max(0, watchers - 1) }

    function resample(n) {
        const out = new Array(n)
        const b = bands, k = b.length
        for (let i = 0; i < n; i++) {
            const lo = Math.floor(i * k / n), hi = Math.max(lo + 1, Math.floor((i + 1) * k / n))
            let m = 0
            for (let j = lo; j < hi && j < k; j++) m = Math.max(m, b[j])
            out[i] = m
        }
        return out
    }

    Process {
        id: proc
        command: ["kvarts-spectrum"]
        running: root.watchers > 0
        stdout: SplitParser {
            onRead: line => {
                // it is sent ~30 a second; drop any that come faster
                const t = Date.now()
                if (t - root._last < 30) return
                try {
                    const m = JSON.parse(line)
                    root.bands = m.b.map(v => v / 1000)
                    root.peak = m.p / 1000
                    root._last = t
                    root.active = m.p > 4
                } catch (e) {}
            }
        }
        // the recorder is gone (the sound server restarted, or it is not installed): try again, not in a tight loop
        onExited: if (root.watchers > 0) retry.start()
    }
    Timer { id: retry; interval: 3000; onTriggered: if (root.watchers > 0) proc.running = true }
    // the sound server sends nothing while nothing plays: after a moment that is silence
    Timer {
        interval: 400; repeat: true; running: root.watchers > 0
        onTriggered: if (root.active && Date.now() - root._last > 800) { root.active = false; root.peak = 0; root.bands = new Array(64).fill(0) }
    }
    onWatchersChanged: if (watchers === 0) { active = false; peak = 0; bands = new Array(64).fill(0) }
}
