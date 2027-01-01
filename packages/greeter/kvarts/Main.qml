import QtQuick
import Kvarts 1.0

// The Kvarts login screen: the shared scene, told about the greeter.
Scene {
    id: view
    required property var greeter
    face: QtObject {
        readonly property var g: view.greeter
        readonly property date now: g.now
        readonly property string user: g.name ?? g.users[g.user] ?? ""
        readonly property var users: g.users
        readonly property real textScale: Theme.textScale
        readonly property var words: ({ password: I18n.tr("Password"), checking: I18n.tr("Checking…"), wrong: I18n.tr("Wrong password"),
                                        name: I18n.tr("Name"), other: I18n.tr("Other user…"), caps: I18n.tr("Caps Lock") })
        readonly property string layout: g.layouts[g.layout] || ""
        readonly property bool waiting: g.waiting
        readonly property bool failed: g.failed
        readonly property bool leaving: Boolean(g.launching)
        readonly property string info: g.info || ""
        // only our own splash is known here; from any other one KWin fades by itself
        readonly property var splash: g.splash && g.splash.package === "kvarts" ? g.splash : null
        readonly property string fontUi: Theme.fontUi
        readonly property string fontMono: Theme.fontMono
        readonly property color red: Theme.redBright
        function opt(k, d) { return Config.get("greeter.kvarts." + k, d) }
        function ms(t) { return Config.get("anim.startup", true) ? Anim.ms(t) : 0 }
        function submit(t) { g.submit(t) }
        function clear() { g.clear() }
        function selectUser(i) { g.selectUser(i) }
        function otherUser(name) { g.otherUser(name) }
        readonly property var nextLayout: g.layouts.length > 1 ? () => g.nextLayout() : null
        readonly property var left: [{ text: I18n.tr("Session: {name}", { name: g.sessions[g.session] || "" }),
                                       choices: g.sessions, chosen: g.session, pick: i => g.selectSession(i) }]
        readonly property var right: opt("power", true) ? [
            { text: I18n.tr("Sleep"), run: () => g.suspend() },
            { text: I18n.tr("Restart"), run: () => g.reboot() },
            { text: I18n.tr("Shut down"), run: () => g.poweroff() }] : []
    }
}
