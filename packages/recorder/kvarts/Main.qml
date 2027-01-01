import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The overlay of the `recorder` slot: instant replay and recording at the top, all their settings below.
// Esc, the same shortcut or a click beside closes it.
PanelWindow {
    id: win
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-recorder"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Theme.scrim(Config.get("recorder.kvarts.dim", 45) / 100 * fx.p)
    visible: open || fx.active

    readonly property bool open: Shell.isOpen("recorder")
    function close() { Shell.close("recorder") }
    function get(key, fallback) { return Config.get("record." + key, fallback) }
    function set(key, value) { Config.set("record." + key, value) }
    function keysOf(id) { const k = Config.get("keys." + id, []); return Array.isArray(k) && k.length ? k[0].replace("Meta", "Super") : "" }
    function size(mb) { return mb >= 1024 ? I18n.tr("{n} GB").replace("{n}", (mb / 1024).toFixed(1)) : I18n.tr("{n} MB").replace("{n}", mb) }

    onVisibleChanged: if (visible) keys.forceActiveFocus()
    onOpenChanged: if (open) { Capture.measure(); keys.forceActiveFocus() }
    Binding { target: Capture; property: "counting"; value: win.visible }
    // how full the buffer is; asked only while it is on the screen
    Timer { interval: 2000; repeat: true; running: win.open && Capture.replay === "on"; onTriggered: Capture.measure() }

    // where the keys start; Esc from anything Tab has reached goes up to the card
    Item { id: keys; focus: true; Keys.onEscapePressed: win.close() }
    MouseArea { anchors.fill: parent; onClicked: win.close() }
    Fx { id: fx; target: cardLoader; shown: win.open; event: "launcher"; edge: "none" }

    component Big: Surface {
        id: big
        property string icon: ""
        property string title: ""
        property string note: ""
        property bool on: false
        property bool hot: false
        default property alias actions: row.data
        width: (parent.width - 16) / 2; height: 112
        color: Theme.raised
        border.color: on ? Theme.accent : Theme.line
        Icon { id: bi; x: 16; y: 16; size: 24; name: big.icon; color: big.hot ? Theme.red : big.on ? Theme.inkBright : Theme.dim }
        Column {
            anchors { left: bi.right; leftMargin: 14; right: parent.right; rightMargin: 14 } y: 11; spacing: 2
            Text { width: parent.width; elide: Text.ElideRight; text: big.title; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold }
            Text { width: parent.width; elide: Text.ElideRight; text: big.note; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
        }
        Row { id: row; anchors { left: parent.left; bottom: parent.bottom; margins: 14 } spacing: 8 }
    }
    component Name: Text {
        color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        width: parent ? parent.width : 0; elide: Text.ElideRight; topPadding: 4
    }

    Loader {
        id: cardLoader
        anchors.centerIn: parent
        active: win.visible
        sourceComponent: Surface {
            material: "menu"
            id: card
            width: Math.min(1060, win.width - 40)
            height: Math.min(body.height + 40, win.height - 40)
        MouseArea { anchors.fill: parent }
        Keys.onEscapePressed: win.close()

        Flickable {
            anchors { fill: parent; margins: 20 }
            contentHeight: body.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height

            Column {
                id: body
                width: parent.width; spacing: 16

                Row {
                    width: parent.width; spacing: 16
                    Big {
                        icon: "media-seek-backward-symbolic"
                        title: I18n.tr("Instant replay")
                        on: Capture.replayOn
                        note: ({ off: I18n.tr("Off"), waiting: I18n.tr("Waiting for a game"), locked: I18n.tr("The screen is locked"), starting: I18n.tr("Starting…") })[Capture.replay]
                            || [Capture.clock(Capture.filledSecs) + " / " + Capture.clock(Capture.replaySecs), win.size(Capture.filledMb), Capture.encoder].filter(s => s).join(" · ")
                        TextButton { text: Capture.replayOn ? I18n.tr("Turn off") : I18n.tr("Turn on"); onClicked: Capture.setReplay(!Capture.replayOn) }
                        TextButton { on: enabled; enabled: Capture.replay === "on" && !Capture.saving
                                     text: Capture.saving ? I18n.tr("Saving…") : I18n.tr("Save") + (win.keysOf("replay_save") ? "  " + win.keysOf("replay_save") : ""); onClicked: Capture.save() }
                    }
                    Big {
                        icon: "media-record-symbolic"
                        title: I18n.tr("Recording")
                        on: Capture.recording; hot: Capture.recording
                        note: Capture.recording ? Capture.clock(Capture.elapsed) + (Capture.micLive ? " · " + I18n.tr("with the microphone") : "") : win.keysOf("record")
                        TextButton { visible: Capture.recording; text: Capture.paused ? I18n.tr("Go on") : I18n.tr("Pause"); onClicked: Capture.pause(!Capture.paused) }
                        TextButton { visible: Capture.recording; on: true; text: I18n.tr("Stop"); onClicked: Capture.stop() }
                        // the overlay goes first, so that it is not in the picture
                        TextButton { visible: !Capture.recording; text: I18n.tr("Screen"); onClicked: { win.close(); Capture.record("screen") } }
                        TextButton { visible: !Capture.recording; text: I18n.tr("Window"); onClicked: { win.close(); Capture.record("window") } }
                        TextButton { visible: !Capture.recording; text: I18n.tr("Region"); onClicked: { win.close(); Capture.record("region") } }
                        TextButton { visible: !Capture.recording && Capture.last !== ""; text: I18n.tr("Show the file"); onClicked: { win.close(); Capture.reveal() } }
                    }
                }
                Text {
                    visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: Capture.connected ? Capture.error : I18n.tr("The recorder does not answer")
                    color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                }

                Row {
                    id: columns
                    width: parent.width; spacing: 24
                    readonly property real part: (width - 2 * spacing) / 3

                    Column {
                        width: columns.part; spacing: 6
                        SectionLabel { text: I18n.tr("Instant replay") }
                        Segmented {
                            options: [{ id: "off", text: I18n.tr("Never") }, { id: "games", text: I18n.tr("In games") }, { id: "always", text: I18n.tr("Always") }]
                            current: win.get("replay_mode", "always"); onPicked: id => win.set("replay_mode", id)
                        }
                        // quadratic: seconds matter in a short replay, minutes in a long one
                        SettingLevel {
                            text: I18n.tr("Length"); icon: "alarm-symbolic"; step: 0.03
                            key: "record.replay_secs"; initial: 300; from: 15; to: 1200; unit: 15; curve: 2
                            label: Capture.clock(number)
                        }
                        Name { text: I18n.tr("Keep it in") }
                        Segmented {
                            options: [{ id: "ram", text: I18n.tr("Memory") }, { id: "disk", text: I18n.tr("Disk") }]
                            current: win.get("replay_store", "ram"); onPicked: id => win.set("replay_store", id)
                        }
                        SettingLevel {
                            visible: win.get("replay_store", "ram") === "ram"
                            text: I18n.tr("Memory limit"); icon: "media-flash-symbolic"; step: 0.03
                            key: "record.replay_max_mb"; initial: 1408; from: 64; to: 8192; unit: 64; curve: 2
                            label: win.size(number)
                        }
                        Name { text: I18n.tr("The buffer takes up to {size}").replace("{size}", win.size(Capture.replayMaxMb)); wrapMode: Text.Wrap }

                        Item { width: 1; height: 4 }
                        SectionLabel { text: I18n.tr("Files") }
                        Row {
                            width: parent.width; spacing: 8
                            FileButton { width: parent.width - reset.width - 8; what: "folder"; mode: "folder"; value: win.get("folder", ""); placeholder: I18n.tr("Folder: Videos"); onPicked: path => win.set("folder", path) }
                            TextButton { id: reset; text: I18n.tr("Reset"); enabled: win.get("folder", "") !== ""; onClicked: win.set("folder", "") }
                        }
                        SettingLevel {
                            text: I18n.tr("Space for replays"); icon: "drive-harddisk-symbolic"; step: 0.02
                            key: "record.limit_gb"; to: 500; unit: 5
                            label: number ? win.size(number * 1024) : I18n.tr("No limit")
                        }
                        Name { visible: win.get("limit_gb", 0) > 0; wrapMode: Text.Wrap; text: I18n.tr("Above it the oldest replays are deleted") }
                        SwitchRow { text: I18n.tr("Tell when a file is saved"); checked: win.get("notify", true); onToggled: on => win.set("notify", on) }
                    }

                    Column {
                        width: columns.part; spacing: 6
                        SectionLabel { text: I18n.tr("Picture") }
                        Name { text: I18n.tr("Quality") }
                        Segmented {
                            options: [{ id: "low", text: I18n.tr("Low") }, { id: "medium", text: I18n.tr("Medium") }, { id: "high", text: I18n.tr("High") }, { id: "max", text: I18n.tr("Maximum") }]
                            current: win.get("quality", "high"); onPicked: id => win.set("quality", id)
                        }
                        SettingLevel {
                            text: I18n.tr("Bitrate limit"); icon: "speedometer-symbolic"; step: 1 / 30
                            key: "record.bitrate"; to: 150; unit: 5
                            label: number ? I18n.tr("{n} Mbit/s").replace("{n}", number) : I18n.tr("Automatic")
                        }
                        Name { text: I18n.tr("Frames per second") }
                        Segmented {
                            options: ["30", "60", "120", "144"].map(n => ({ id: n, text: n }))
                            current: String(win.get("fps", "60")); onPicked: id => win.set("fps", id)
                        }
                        Name { text: I18n.tr("Size") }
                        Segmented {
                            options: [{ id: "0", text: I18n.tr("Native") }].concat(["1440", "1080", "720"].map(n => ({ id: n, text: n + "p" })))
                            current: String(win.get("height", "0")); onPicked: id => win.set("height", id)
                        }
                        Name { text: I18n.tr("Format") }
                        Segmented {
                            options: [{ id: "h264", text: "H.264" }, { id: "hevc", text: "HEVC" }, { id: "av1", text: "AV1" }]
                            current: win.get("codec", "h264"); onPicked: id => win.set("codec", id)
                        }
                        Name { text: I18n.tr("Encode on") }
                        Segmented {
                            options: [{ id: "auto", text: I18n.tr("Graphics card") }, { id: "software", text: I18n.tr("Processor") }]
                            current: win.get("encoder", "auto"); onPicked: id => win.set("encoder", id)
                        }
                        ChoiceRow {
                            text: I18n.tr("Monitor")
                            options: [{ id: "", text: I18n.tr("Automatic") }].concat(Quickshell.screens.map(s => ({ id: s.name, text: s.name + " · " + s.model })))
                            current: win.get("screen", ""); onPicked: id => win.set("screen", id)
                        }
                        SwitchRow { text: I18n.tr("Show the pointer"); checked: win.get("cursor", true); onToggled: on => win.set("cursor", on) }
                    }

                    Column {
                        width: columns.part; spacing: 6
                        SectionLabel { text: I18n.tr("Sound") }
                        SwitchRow { text: I18n.tr("System sound"); icon: "audio-volume-high-symbolic"; checked: win.get("audio_system", true); onToggled: on => win.set("audio_system", on) }
                        SettingLevel {
                            visible: win.get("audio_system", true)
                            text: I18n.tr("Volume"); icon: "audio-volume-high-symbolic"; step: 0.025
                            key: "record.system_volume"; initial: 100; to: 200; unit: 5
                            label: number + " %"
                        }
                        ChoiceRow {
                            visible: win.get("audio_system", true)
                            text: I18n.tr("Take the sound of")
                            options: [{ id: "", text: I18n.tr("The default output") }].concat(Audio.sinks.map(s => ({ id: s.name, text: s.description })))
                            current: win.get("system_device", ""); onPicked: id => win.set("system_device", id)
                        }
                        SwitchRow { text: I18n.tr("Microphone"); icon: "audio-input-microphone-symbolic"; checked: win.get("audio_mic", false)
                                    sub: !checked && win.get("replay_mode", "always") !== "off" ? I18n.tr("Switching it on clears the replay") : ""; onToggled: on => win.set("audio_mic", on) }
                        SettingLevel {
                            visible: win.get("audio_mic", false)
                            text: I18n.tr("Volume"); icon: "audio-input-microphone-symbolic"; step: 0.025
                            key: "record.mic_volume"; initial: 100; to: 200; unit: 5
                            label: number + " %"
                        }
                        ChoiceRow {
                            visible: win.get("audio_mic", false)
                            text: I18n.tr("Which microphone")
                            options: [{ id: "", text: I18n.tr("The default microphone") }].concat(Audio.sources.map(s => ({ id: s.name, text: s.description })))
                            current: win.get("mic_device", ""); onPicked: id => win.set("mic_device", id)
                        }
                        SwitchRow { text: I18n.tr("Separate tracks"); sub: I18n.tr("For editing: players play only the first"); checked: win.get("separate", false); onToggled: on => win.set("separate", on) }

                        SectionLabel { text: I18n.tr("Keys"); action: I18n.tr("Change"); onActed: { win.close(); Shell.openSettings("shortcuts") } }
                        Repeater {
                            model: [
                                { id: "recorder", text: I18n.tr("Open the recording overlay") },
                                { id: "replay_save", text: I18n.tr("Save the instant replay") },
                                { id: "replay_save_short", text: I18n.tr("Save the last 15 seconds") },
                                { id: "replay_toggle", text: I18n.tr("Turn instant replay on or off") },
                                { id: "record", text: I18n.tr("Start or stop screen recording") },
                                { id: "record_pause", text: I18n.tr("Pause the recording or go on") },
                                { id: "record_mic", text: I18n.tr("Record the microphone or not") },
                            ]
                            Item {
                                required property var modelData
                                width: parent.width; height: 24
                                Text { anchors { left: parent.left; right: combo.left; rightMargin: 8; verticalCenter: parent.verticalCenter } elide: Text.ElideRight
                                       text: parent.modelData.text; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
                                Text { id: combo; anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                       text: win.keysOf(parent.modelData.id) || "—"; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                            }
                        }
                    }
                }
            }
        }
    }
    }
}
