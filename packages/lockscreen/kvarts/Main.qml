import QtQuick
import "../../greeter/kvarts"   // Scene.qml: the login and the lock screen are one scene, kept in one place

// The Kvarts lock screen: the shared scene, told about the locker.
// Pure QtQuick (no Quickshell, no org.kde.plasma.*): hosted by org.kvarts.lockscreen inside kscreenlocker_greet.
Scene {
    id: view
    required property var lock
    face: QtObject {
        readonly property var l: view.lock
        readonly property date now: l.now
        readonly property string user: l.user
        readonly property string layout: l.layout || ""
        readonly property bool waiting: l.waiting
        readonly property bool failed: l.failed
        // the last frame stays: KWin dissolves it into the desktop (kwin/unlock)
        readonly property bool leaving: false
        readonly property string info: l.info || ""
        readonly property bool fromMark: false
        readonly property string fontUi: l.theme.fontUi || "Onest"
        readonly property string fontMono: l.theme.fontMono || "IBM Plex Mono"
        readonly property color red: l.theme.redBright || l.theme.red || "#f0574d"
        function opt(k, d) { return l.cfg("kvarts." + k, d) }
        readonly property var words: {
            const I18n = view.lock   // the locker translates; named so that kvarts-i18n finds the strings
            return { password: I18n.tr("Password"), checking: I18n.tr("Checking…"), wrong: I18n.tr("Wrong password"),
                     name: "", other: "", caps: I18n.tr("Caps Lock"), sleep: I18n.tr("Sleep") }
        }
        function ms(t) { return l.ms ? l.ms(t) : t }
        function submit(t) { l.submit(t) }
        function clear() { l.clear() }
        readonly property var users: null
        readonly property var nextLayout: null
        readonly property var left: []
        readonly property var right: opt("power", true) && l.canSuspend ? [{ text: words.sleep, run: () => l.suspend() }] : []
    }
}
