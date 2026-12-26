import Quickshell
import QtQuick
import Kvarts 1.0

// Loads a swappable part of the shell from a package (`url` = its Main.qml, from configd's `pkg.*`)
// and builds it again whenever the choice changes. A package that fails to load is reported and
// replaced by the built-in one (`fallback`), so a broken third-party panel never leaves you without one. The
// failure is also reported to kvarts-shelld, which disables the package and tells the user (Shell.loadFailed).
Scope {
    id: host
    property string slot
    property string url
    property string fallback
    property var props: ({})
    property var check: null        // (object) => why it cannot be used, "" when it can
    property QtObject into: null    // the parent of what is built, for a package that is an Item inside a window
    property QtObject obj: null
    // packages load only from the user's kvarts data dir or the system one; a stray config value must not pull in other code
    function trusted(u) {
        const s = String(u)
        if (s.indexOf("..") >= 0) return false
        return s.startsWith("file://" + Quickshell.env("HOME") + "/.local/share/kvarts/") || s.startsWith("file:///usr/share/")
    }
    function make(u) {
        if (!trusted(u)) {
            console.warn("kvarts package", u, "is outside the allowed package directories")
            Shell.loadFailed(slot, u, "outside the allowed package directories")
            return null
        }
        const c = Qt.createComponent(u)
        if (c.status !== Component.Ready) {
            console.warn("kvarts package", u, c.errorString())
            Shell.loadFailed(slot, u, c.errorString())
            return null
        }
        const o = c.createObject(host.into || host, host.props)
        const why = !o ? "could not be created" : host.check ? host.check(o) : ""
        if (!why) return o
        console.warn("kvarts package", u, why)
        Shell.loadFailed(slot, u, why)
        if (o) o.destroy()
        return null
    }
    function reload() {
        if (obj) obj.destroy()
        obj = null
        if (!url || !Config.ready) return
        obj = make(url)
        if (!obj && fallback && fallback !== url) obj = make(fallback)
    }
    // KWin's "close window" (Super + middle click) reaches the panel and the rest of the shell too: the window is built anew.
    // A `closable` slot (slots.toml) takes it as "dismiss": the notifications are cleared, a popup is closed, so the
    // new window does not bring them back. Not more often than every 300 ms: a held button must not make a loop.
    property bool closable: false
    property double lastClosed: 0
    Connections {
        target: host.obj; ignoreUnknownSignals: true
        function onClosed() {
            const now = Date.now()
            if (now - host.lastClosed < 300) return
            host.lastClosed = now
            if (host.closable) {
                if (host.slot === "notifications") for (const n of Notifications.list) Notifications.dismiss(n.id)
                else Shell.close(host.slot === "session-menu" ? "session_menu" : host.slot)
            }
            comeBack.restart()
        }
    }
    Timer { id: comeBack; interval: 50; onTriggered: host.reload() }
    onUrlChanged: Qt.callLater(reload)
    // `url` usually changes with the first snapshot too: callLater makes the two one reload
    readonly property bool ready: Config.ready
    onReadyChanged: Qt.callLater(reload)
    Component.onCompleted: reload()
    Component.onDestruction: if (obj) obj.destroy()
}
