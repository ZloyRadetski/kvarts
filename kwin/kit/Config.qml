pragma Singleton
import QtQuick
import QtCore

// `Config` for pictures drawn inside KWin (the Alt+Tab switcher). KWin has no Quickshell and its QML may not read
// files, but it may read settings: kvarts-configd keeps the look (theme, animations, `wm.*`) and the translations in
// $XDG_RUNTIME_DIR/kvarts/kwin-look.ini as JSON. Call `refresh()` when the picture opens; it re-reads only a file
// that changed, so a new theme shows without a restart of KWin.
QtObject {
    id: root
    property var values: ({})
    property var messages: ({})
    property string look: ""
    property string words: ""
    readonly property Settings file: Settings {
        location: StandardPaths.writableLocation(StandardPaths.RuntimeLocation) + "/kvarts/kwin-look.ini"
    }

    function get(key, fallback) {
        let v = values
        for (const part of key.split(".")) {
            if (v === undefined || v === null) return fallback
            v = v[part]
        }
        return v === undefined || v === null ? fallback : v
    }
    function refresh() {
        file.sync()
        const l = String(file.value("look", "")), w = String(file.value("words", ""))
        try { if (l !== look) { values = JSON.parse(l || "{}"); look = l } } catch (e) { console.warn("kvarts: the look", e) }
        try { if (w !== words) { messages = JSON.parse(w || "{}"); words = w } } catch (e) { console.warn("kvarts: the words", e) }
    }
    Component.onCompleted: refresh()
}
