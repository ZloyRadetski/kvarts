pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Sound effects API for packages (freedesktop sound theme events or package-local audio files).
//
//   Sound.enabled            true when Settings → Sound → Play event sounds (`look.sounds`) is on
//   Sound.theme              active sound theme id (`look.sound_theme`)
//   Sound.play(name)         play a freedesktop event (e.g. "bell", "complete", "message-new-instant",
//                            "device-added", "power-plug") or a relative/trusted audio file inside the package.
//                            Respects `Sound.enabled` unless `Sound.play(name, true)` is passed.
Singleton {
    id: root

    readonly property bool enabled: !!Config.get("look.sounds", true)
    readonly property string theme: String(Config.get("look.sound_theme", ""))

    property double _lastPlayedAt: 0
    readonly property var _audioExt: /\.(oga|ogg|wav|mp3|flac|opus)$/i

    function _playCmd(cmd, now) {
        if (!slotA.running) {
            _lastPlayedAt = now
            slotA.command = cmd
            slotA.running = true
            return true
        }
        if (!slotB.running) {
            _lastPlayedAt = now
            slotB.command = cmd
            slotB.running = true
            return true
        }
        return false
    }

    function play(name, force) {
        if (!name || (!enabled && !force)) return false
        const s = String(name).trim()
        if (!s || s.length > 256 || /[\r\n\0]/.test(s)) return false

        const now = Date.now()
        if (now - _lastPlayedAt < 100) return false

        // Package-local file URL (`Qt.resolvedUrl("ding.ogg")`)
        if (s.startsWith("file://")) {
            let path = s.slice(7)
            try { path = decodeURIComponent(path) } catch (e) {}
            if (!path || /[\r\n\0]/.test(path) || path.indexOf("..") >= 0) return false
            if (!OwnCode.trusted("file://" + path) || !_audioExt.test(path)) return false
            return _playCmd([
                "sh", "-c",
                "[ -f \"$1\" ] && (pw-play \"$1\" 2>/dev/null || paplay \"$1\" 2>/dev/null)",
                "kvarts-sound", path
            ], now)
        }

        // Relative path inside the running standalone extension folder
        if (s.indexOf("/") >= 0 || _audioExt.test(s)) {
            if (s.indexOf("..") >= 0 || s.startsWith("/") || !_audioExt.test(s)) return false
            const extId = Config.extId
            if (!extId) return false
            const dataHome = Quickshell.env("XDG_DATA_HOME") || (Quickshell.env("HOME") + "/.local/share")
            const userFile = dataHome + "/kvarts/extensions/" + extId + "/" + s
            const builtinFile = dataHome + "/kvarts/builtin/extensions/" + extId + "/" + s
            return _playCmd([
                "sh", "-c",
                "for f in \"$1\" \"$2\"; do if [ -f \"$f\" ]; then pw-play \"$f\" 2>/dev/null || paplay \"$f\" 2>/dev/null; exit 0; fi; done",
                "kvarts-sound", userFile, builtinFile
            ], now)
        }

        // Freedesktop sound theme event name (e.g. "bell", "complete", "message-new-instant")
        if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(s)) return false
        const th = theme && /^[A-Za-z0-9._-]+$/.test(theme) ? theme : ""
        return _playCmd([
            "sh", "-c",
            "ev=$1; th=$2; set --; " +
            "[ -n \"$th\" ] && set -- \"$HOME/.local/share/sounds/$th\" \"/usr/share/sounds/$th\"; " +
            "for d in \"$@\" /usr/share/sounds/freedesktop /usr/share/sounds/ocean; do " +
            "  [ -d \"$d\" ] || continue; " +
            "  f=$(find \"$d\" -maxdepth 3 -name \"$ev.*\" 2>/dev/null | head -1); " +
            "  if [ -n \"$f\" ]; then pw-play \"$f\" 2>/dev/null || paplay \"$f\" 2>/dev/null; exit 0; fi; " +
            "done; " +
            "if command -v canberra-gtk-play >/dev/null 2>&1; then canberra-gtk-play -i \"$ev\" 2>/dev/null; fi",
            "kvarts-sound", s, th
        ], now)
    }

    Process { id: slotA }
    Process { id: slotB }
}
