import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the privacy center: who watches the screen, who listens to the microphone, who uses the camera
MenuColumn {
    id: root
    property real now: Date.now() / 1000
    Timer { interval: 1000; repeat: true; running: Privacy.casts.length > 0; triggeredOnStart: true; onTriggered: root.now = Date.now() / 1000 }

    function seen(t) {
        if (t.kind === "output") return I18n.tr("Screen %1").arg(t.name)
        if (t.kind === "region") return I18n.tr("Part of the screen %1").arg(t.output)
        const w = Windows.windows.find(w => w.id === t.id)
        return w ? I18n.tr("Window: %1").arg(w.title || w.app) : I18n.tr("A window")
    }
    function castName(c) {
        return c.kind === "share" ? Privacy.appName(c.app) : c.kind === "recording" ? I18n.tr("Screen recording") : I18n.tr("Instant replay")
    }
    function stop(c) {
        if (c.kind === "share") Privacy.stop(c.id)
        else if (c.kind === "recording") Capture.stop()
        else Capture.setReplay(false)
    }
    // our own recorder is a stream like any other
    function ours(app) { return String(app).startsWith("kvarts-record") }
    // named here, so that it is connected by the time a button is pressed
    readonly property bool recorder: Capture.connected

    component User: Item {
        id: user
        property string app: ""
        property bool own: false
        property string name: ""
        property string what: ""
        property string time: ""
        property string action: ""
        signal acted()
        width: parent ? parent.width : 0; height: Theme.rowH
        AppIcon { visible: !user.own; x: 6; size: 24; app: user.app; anchors.verticalCenter: parent.verticalCenter }
        Icon { visible: user.own; x: 8; size: 20; name: "media-record-symbolic"; anchors.verticalCenter: parent.verticalCenter }
        Column {
            anchors { left: parent.left; leftMargin: 42; right: end.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
            spacing: 1
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: user.name; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
            Row {
                width: parent.width; spacing: 8
                Text { width: Math.min(implicitWidth, parent.width - (user.time ? clock.width + 8 : 0)); elide: Text.ElideRight; textFormat: Text.PlainText
                       text: user.what; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
                Text { id: clock; visible: user.time !== ""; text: user.time; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
            }
        }
        TextButton { id: end; visible: user.action !== ""; width: visible ? implicitWidth : 0; anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter } text: user.action; onClicked: user.acted() }
    }

    SectionLabel { visible: Privacy.casts.length > 0; note: String(Privacy.casts.length).padStart(2, "0"); text: I18n.tr("Screen") }
    Repeater {
        model: Privacy.casts
        User {
            required property var modelData
            app: modelData.app; own: modelData.kind !== "share"
            name: root.castName(modelData); what: root.seen(modelData.target)
            time: Capture.clock(Math.max(0, Math.floor(root.now - modelData.since)))
            action: I18n.tr("Stop"); onActed: root.stop(modelData)
        }
    }
    SectionLabel {
        visible: Privacy.microphones.length > 0; note: String(Privacy.microphones.length).padStart(2, "0"); text: I18n.tr("Microphone")
        action: Audio.micMuted ? I18n.tr("Unmute") : I18n.tr("Mute"); onActed: Audio.toggleMicMute()
    }
    Repeater {
        model: Privacy.microphones
        User {
            required property var modelData
            app: modelData.app; own: root.ours(modelData.app)
            name: own ? I18n.tr("Kvarts recording") : Privacy.appName(modelData.app, modelData.name); what: modelData.device
        }
    }
    SectionLabel { visible: Privacy.cameras.length > 0; note: String(Privacy.cameras.length).padStart(2, "0"); text: I18n.tr("Camera") }
    Repeater {
        model: Privacy.cameras
        User {
            required property var modelData
            app: modelData.app
            name: Privacy.appName(modelData.app, modelData.name); what: modelData.device
        }
    }
    // what the others do not see; KWin still shows such a window to a program that shares that very window
    readonly property var secret: Windows.windows.filter(w => w.hidden)
    SectionLabel { visible: root.secret.length > 0; note: String(root.secret.length).padStart(2, "0"); text: I18n.tr("Hidden windows") }
    Repeater {
        model: root.secret
        User {
            required property var modelData
            app: modelData.app
            name: modelData.title || modelData.app
            what: (modelData.hidden === "vault" ? I18n.tr("Password manager") : modelData.hidden === "app" ? I18n.tr("Always hidden") : I18n.tr("Hidden by you"))
                + ", " + Windows.lookName(modelData.look)
            action: I18n.tr("Show"); onActed: Windows.hide([modelData.id], false)
        }
    }
}
