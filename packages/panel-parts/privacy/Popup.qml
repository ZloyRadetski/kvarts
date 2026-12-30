import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the privacy center: who watches the screen, who listens to the microphone, who uses the camera.
// Its picture is an iris that stands the wider open, the more of them there are.
MenuColumn {
    id: root
    spacing: 0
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

    readonly property int count: Privacy.casts.length + Privacy.microphones.length + Privacy.cameras.length
    readonly property int kinds: (Privacy.casts.length > 0) + (Privacy.microphones.length > 0) + (Privacy.cameras.length > 0)
    property Component hero: Component {
        Item {
            id: top
            implicitHeight: 300
            function play() { iris.play() }
            Iris { id: iris; anchors { right: parent.right; rightMargin: Theme.s2; verticalCenter: parent.verticalCenter } width: Math.min(250, parent.width * 0.57); height: width; open: root.kinds / 3 }
            Column {
                anchors { left: parent.left; leftMargin: Theme.s3 + Theme.s1; right: iris.left; rightMargin: Theme.s1; bottom: parent.bottom; bottomMargin: Theme.s4 }
                spacing: Theme.s1
                Figure { width: parent.width; height: Math.round(Theme.fHero * 1.55); weight: Font.ExtraBold; sample: "00"; text: String(root.count) }
                Item { width: 1; height: Theme.s2 }
                Text { width: parent.width; wrapMode: Text.Wrap; text: I18n.trn("access is open", "accesses are open", root.count); color: Theme.inkBright
                       font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
                Text { width: parent.width; wrapMode: Text.Wrap; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                       text: Privacy.casts.length ? I18n.tr("The screen is seen by others") : Privacy.cameras.length ? I18n.tr("The camera is on") : Privacy.microphones.length ? I18n.tr("The microphone is on") : I18n.tr("Nobody watches or listens") }
            }
        }
    }

    component User: Item {
        id: user
        property string icon: ""
        property bool lit: true
        property bool rule: true
        property string name: ""
        property string what: ""
        property string time: ""
        property string action: ""
        signal acted()
        width: parent ? parent.width : 0; height: 62
        Cut { id: lamp; width: 40; height: 40; anchors.verticalCenter: parent.verticalCenter; size: Theme.rTile; fill: user.lit ? Style.button.on.fill : Theme.raised
              Icon { anchors.centerIn: parent; size: 20; name: user.icon; color: user.lit ? Style.button.on.text : Theme.ink } }
        Column {
            anchors { left: lamp.right; leftMargin: 12; right: end.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
            spacing: 2
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: user.name; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
            Row {
                width: parent.width; spacing: 8
                Text { width: Math.min(implicitWidth, parent.width - (user.time ? clock.width + 8 : 0)); elide: Text.ElideRight; textFormat: Text.PlainText
                       text: user.what; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                Text { id: clock; visible: user.time !== ""; text: user.time; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
            }
        }
        TextButton { id: end; visible: user.action !== ""; width: visible ? implicitWidth : 0; anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: user.action; onClicked: user.acted() }
        Rectangle { visible: user.rule; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    }

    Repeater {
        model: Privacy.casts
        User {
            required property var modelData
            icon: modelData.kind === "share" ? "video-display-symbolic" : "media-record-symbolic"
            name: root.castName(modelData); what: root.seen(modelData.target)
            time: Capture.clock(Math.max(0, Math.floor(root.now - modelData.since)))
            action: I18n.tr("Stop"); onActed: root.stop(modelData)
        }
    }
    Repeater {
        model: Privacy.microphones
        User {
            required property var modelData; required property int index
            icon: Audio.micMuted ? "microphone-sensitivity-muted-symbolic" : "audio-input-microphone-symbolic"; lit: !Audio.micMuted
            name: root.ours(modelData.app) ? I18n.tr("Kvarts recording") : Privacy.appName(modelData.app, modelData.name)
            what: I18n.tr("Microphone") + (modelData.device ? " · " + modelData.device : "")
            // one switch for the microphone, whoever listens
            action: index ? "" : Audio.micMuted ? I18n.tr("Unmute") : I18n.tr("Mute"); onActed: Audio.toggleMicMute()
        }
    }
    Repeater {
        model: Privacy.cameras
        User {
            required property var modelData
            icon: "camera-web-symbolic"
            name: Privacy.appName(modelData.app, modelData.name); what: I18n.tr("Camera") + (modelData.device ? " · " + modelData.device : "")
        }
    }
    // what the others do not see; KWin still shows such a window to a program that shares that very window
    readonly property var secret: Windows.windows.filter(w => w.hidden)
    SectionLabel { visible: root.secret.length > 0; note: String(root.secret.length).padStart(2, "0"); text: I18n.tr("Hidden windows") }
    Repeater {
        model: root.secret
        User {
            required property var modelData
            icon: "system-lock-screen-symbolic"; lit: false; rule: false
            name: modelData.title || modelData.app
            what: (modelData.hidden === "vault" ? I18n.tr("Password manager") : modelData.hidden === "app" ? I18n.tr("Always hidden") : I18n.tr("Hidden by you"))
                + ", " + Windows.lookName(modelData.look)
            action: I18n.tr("Show"); onActed: Windows.hide([modelData.id], false)
        }
    }
}
