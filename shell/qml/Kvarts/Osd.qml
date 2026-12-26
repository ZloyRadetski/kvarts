pragma Singleton
import Quickshell
import QtQuick

// The short indicator: what just changed (volume, microphone, keyboard layout, player). The platform decides when and
// what, an `osd` package only draws it (packages/osd/README.md):
//   Osd.kind      "volume" | "microphone" | "brightness" | "layout" | "media" | "weather"
//   Osd.icon      freedesktop icon name
//   Osd.text      what to read
//   Osd.value     0..1 for a bar, -1 for none
//   Osd.names / Osd.levels   several bars, one per screen (brightness); empty otherwise
//   Osd.serial    goes up each time there is something to show
//   Osd.output    the screen the pointer was on then; the shell puts the window there
// The multimedia keys are answered here too, so they work with any package.
Singleton {
    id: root
    property string kind: ""
    property string icon: ""
    property string text: ""
    property real value: -1
    property var names: []          // one line per screen (brightness), else empty; changes only with the set of screens
    property var levels: []         // 0..1 for each of the names; changes on every turn
    property int serial: 0
    property string output: ""

    function show(kind, icon, text, value, names, levels) {
        root.kind = kind; root.icon = icon; root.text = text; root.value = value; const n = names || []
        // the lines are rebuilt only when the screens change: new objects each time would redraw the bars from zero
        if (JSON.stringify(n) !== JSON.stringify(root.names)) root.names = n
        root.levels = levels || []
        root.output = Windows.pointerOutput     // before `serial`: the window moves while still hidden
        root.serial++
    }
    // the texts below are written once, not bound: the catalog and the players have to be there before the first key
    readonly property string language: I18n.lang
    readonly property bool hasPlayer: Media.active
    // the first values arrive from the services after start: they are not changes
    property var _levels: ({})
    property bool armed: false
    Timer { interval: 2000; running: true; onTriggered: root.armed = true }

    function volume() {
        if (!Audio.available) show("volume", "audio-volume-muted-symbolic", I18n.tr("No output device"), -1)
        else show("volume", Audio.icon, Audio.muted ? I18n.tr("Muted") : Math.round(Audio.volume * 100) + " %", Audio.muted ? 0 : Audio.volume)
    }
    function microphone() {
        if (!Audio.micAvailable) show("microphone", "microphone-sensitivity-muted-symbolic", I18n.tr("No microphone"), -1)
        else show("microphone", Audio.micMuted ? "microphone-sensitivity-muted-symbolic" : "audio-input-microphone-symbolic",
                  Audio.micMuted ? I18n.tr("Microphone off") : I18n.tr("Microphone on"), -1)
    }
    function snow() {
        const on = !Config.get("weather.on", false)
        Config.set("weather.on", on)
        // outside the chosen days nothing falls: say why
        show("weather", "weather-snow-symbolic", !on ? I18n.tr("Snow off") : Config.get("weather.by_dates", false) ? I18n.tr("Snow on, on the chosen days") : I18n.tr("Snow on"), -1)
    }
    function light() {
        const d = Brightness.displays
        if (!d.length) return
        const v = Math.max(...d.map(x => x.percent))
        // a laptop panel has no name of its own
        const multi = d.length > 1
        const names = multi ? d.map((x, i) => x.name || (i === 0 ? I18n.tr("Built-in display") : I18n.tr("Display") + " " + (i + 1))) : []
        show("brightness", "display-brightness-symbolic", multi ? I18n.tr("Brightness") : v + " %", v / 100, names, multi ? d.map(x => x.percent / 100) : [])
    }
    function player(icon) {
        if (hasPlayer) show("media", icon, [Media.artist, Media.title].filter(s => !!s).join(" — "), -1)
    }
    Connections {
        target: Audio
        function onVolumeChanged() { if (root.armed) root.volume() }
        function onMutedChanged() { if (root.armed) root.volume() }
        function onMicMutedChanged() { if (root.armed) root.microphone() }
    }
    Connections {
        target: Brightness
        // the slider lives in another process: its change reaches here as new values from the window service
        function onDisplaysChanged() {
            const was = root._levels, now = {}
            let moved = false
            for (const d of Brightness.displays) { now[d.id] = d.percent; if (was[d.id] !== undefined && was[d.id] !== d.percent) moved = true }
            root._levels = now
            if (moved && root.armed) root.light()
        }
    }
    Connections {
        target: Keyboard
        function onCurrentChanged() {
            const l = Keyboard.layouts[Keyboard.current]
            if (root.armed && l) root.show("layout", "input-keyboard-symbolic", l.name || Keyboard.code, -1)
        }
    }
    Connections {
        target: Windows
        // a key at the limit changes nothing, and still wants an answer: show in any case
        function onShortcut(name, output) {
            if (name === "volume_up" || name === "volume_down") {
                if (Audio.muted) Audio.toggleMute()
                Audio.changeVolume(name === "volume_up" ? 0.05 : -0.05)
                root.volume()
            } else if (name === "volume_mute") { Audio.toggleMute(); root.volume() }
            // the switch itself is shown by onMicMutedChanged, once it has happened
            else if (name === "mic_mute") { if (Audio.micAvailable) Audio.toggleMicMute(); else root.microphone() }
            else if (name === "snow") root.snow()
            else if (name === "brightness_up" || name === "brightness_down") {
                const step = name === "brightness_up" ? 5 : -5
                Brightness.displays.forEach(d => Brightness.set(d.id, d.percent + step))
                root.light()
            }
            else if (name === "media_play") { Media.playPause(); root.player("media-playback-start-symbolic") }
            else if (name === "media_next") { Media.next(); root.player("media-skip-forward-symbolic") }
            else if (name === "media_previous") { Media.previous(); root.player("media-skip-backward-symbolic") }
        }
    }
}
